//! The decoders the engine's audio thread pulls samples from.
//!
//! Generic code is compiled in the crate that names its types, at that crate's optimisation
//! level. Providers live in crates built without the sound path's optimisations, so a decoder over
//! a provider's own reader type would decode every sample in an unoptimised loop. [`Media`] puts
//! any reader behind one type instead, and [`Decoded`] holds the decoder over it, so the decoder
//! and the loop that drains it are compiled here, whoever opened them.

use std::f32::consts::FRAC_1_SQRT_2;
use std::io::{self, IoSliceMut, Read, Seek, SeekFrom};
use std::time::Duration;

use rodio::Source;
use rodio::decoder::DecoderBuilder;
use rodio::source::SeekError;
use symphonia::core::audio::{Channels, Position};
use symphonia::core::codecs::audio::AudioCodecParameters;
use symphonia::core::codecs::audio::well_known::{
    CODEC_ID_AAC, CODEC_ID_ALAC, CODEC_ID_FLAC, CODEC_ID_MP3, CODEC_ID_OPUS, CODEC_ID_PCM_MULAW,
    CODEC_ID_PCM_S32LE, CODEC_ID_VORBIS,
};

use crate::aac::Aac;
use crate::audio::Trimmed;
use crate::opus::Opus;

const FRONT: Position = Position::FRONT_LEFT
    .union(Position::FRONT_RIGHT)
    .union(Position::FRONT_CENTER);
const LEFT: Position = Position::REAR_LEFT
    .union(Position::SIDE_LEFT)
    .union(Position::FRONT_LEFT_CENTER)
    .union(Position::TOP_FRONT_LEFT)
    .union(Position::TOP_REAR_LEFT);
const RIGHT: Position = Position::REAR_RIGHT
    .union(Position::SIDE_RIGHT)
    .union(Position::FRONT_RIGHT_CENTER)
    .union(Position::TOP_FRONT_RIGHT)
    .union(Position::TOP_REAR_RIGHT);

type Share = [f32; 2];

/// A provider's reader, put behind one type so the decoder over it is the same type for every
/// provider. Every read and seek goes straight through to the reader.
pub struct Media(Box<dyn Readable>);

/// What a decoder reads from.
trait Readable: Read + Seek + Send + Sync {}

impl<T: Read + Seek + Send + Sync> Readable for T {}

impl Media {
    pub fn new(reader: impl Read + Seek + Send + Sync + 'static) -> Self {
        Self(Box::new(reader))
    }
}

impl Read for Media {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.0.read_vectored(bufs)
    }

    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.0.read_to_end(buf)
    }

    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.0.read_to_string(buf)
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.0.read_exact(buf)
    }
}

impl Seek for Media {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }

    fn stream_position(&mut self) -> io::Result<u64> {
        self.0.stream_position()
    }

    fn seek_relative(&mut self, offset: i64) -> io::Result<()> {
        self.0.seek_relative(offset)
    }
}

/// A rodio decoder builder with Sonora's own AAC and Opus decoders in place of the ones rodio
/// brings. Every track a provider decodes is opened through it.
pub fn builder() -> DecoderBuilder<Media> {
    rodio::Decoder::builder()
        .with_symphonia_decoder::<Aac>()
        .with_symphonia_decoder::<Opus>()
}

/// The codec a stream is in, with the bits per sample of a lossless one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Flac { depth: u8 },
    Alac { depth: u8 },
    Pcm { depth: u8 },
    Aac,
    Vorbis,
    Mp3,
    Opus,
}

impl Codec {
    /// The codec a decoder was opened for. `None` for one not listed here, and for a lossless
    /// stream that does not say its bit depth.
    fn of(params: &AudioCodecParameters) -> Option<Self> {
        let depth = || u8::try_from(params.bits_per_coded_sample.or(params.bits_per_sample)?).ok();
        Some(match params.codec {
            CODEC_ID_FLAC => Self::Flac { depth: depth()? },
            // only the cookie an ALAC stream opens with names its depth, in its sixth byte
            CODEC_ID_ALAC => Self::Alac {
                depth: *params.extra_data.as_deref()?.get(5)?,
            },
            CODEC_ID_AAC => Self::Aac,
            CODEC_ID_VORBIS => Self::Vorbis,
            CODEC_ID_MP3 => Self::Mp3,
            CODEC_ID_OPUS => Self::Opus,
            codec if (CODEC_ID_PCM_S32LE..=CODEC_ID_PCM_MULAW).contains(&codec) => {
                Self::Pcm { depth: depth()? }
            }
            _ => return None,
        })
    }
}

/// A track's decoder as the engine plays it: every sample the decoder yields, or the part of
/// them an MP4 edit list says should be heard, with more than two channels folded to stereo.
pub struct Decoded {
    inner: Inner,
    codec: Option<Codec>,
    shares: Vec<Share>,
}

enum Inner {
    Whole(rodio::Decoder<'static, Media>),
    Trimmed(Trimmed<rodio::Decoder<'static, Media>>),
}

impl Decoded {
    /// Every sample `decoder` yields.
    pub fn new(decoder: rodio::Decoder<'static, Media>) -> Self {
        Self {
            codec: decoder.codec_params().and_then(Codec::of),
            shares: shares_of(&decoder),
            inner: Inner::Whole(decoder),
        }
    }

    /// The samples of `decoder` from `skip` on, and only the `take` that follow when it is
    /// given, as [`Trimmed`] cuts them.
    pub fn trimmed(
        decoder: rodio::Decoder<'static, Media>,
        skip: Duration,
        take: Option<Duration>,
    ) -> Self {
        Self {
            codec: decoder.codec_params().and_then(Codec::of),
            shares: shares_of(&decoder),
            inner: Inner::Trimmed(Trimmed::new(decoder, skip, take)),
        }
    }

    /// The codec the stream itself turned out to be in, when it is one Sonora names.
    pub fn codec(&self) -> Option<Codec> {
        self.codec
    }

    pub fn channels(&self) -> u16 {
        match self.shares.is_empty() {
            true => self.stored_channels(),
            false => 2,
        }
    }

    pub fn stored_channels(&self) -> u16 {
        match &self.inner {
            Inner::Whole(decoder) => decoder.channels().get(),
            Inner::Trimmed(trimmed) => trimmed.channels().get(),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        match &self.inner {
            Inner::Whole(decoder) => decoder.sample_rate().get(),
            Inner::Trimmed(trimmed) => trimmed.sample_rate().get(),
        }
    }

    pub fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        match &mut self.inner {
            Inner::Whole(decoder) => decoder.try_seek(position),
            Inner::Trimmed(trimmed) => trimmed.try_seek(position),
        }
    }

    /// Pulls up to `wanted` samples onto the end of `samples`, each multiplied by `gain`, and
    /// hands the buffer back. Fewer than `wanted` means the track ended.
    pub fn take(&mut self, wanted: usize, gain: f32, samples: Vec<f32>) -> Vec<f32> {
        match &mut self.inner {
            Inner::Whole(decoder) => fill(decoder, &self.shares, wanted, gain, samples),
            Inner::Trimmed(trimmed) => fill(trimmed, &self.shares, wanted, gain, samples),
        }
    }
}

/// [`Decoded::take`] for one kind of source.
fn fill(
    source: &mut impl Source,
    shares: &[Share],
    wanted: usize,
    gain: f32,
    mut samples: Vec<f32>,
) -> Vec<f32> {
    if shares.is_empty() {
        for sample in source.by_ref().take(wanted) {
            samples.push(sample * gain);
        }
        return samples;
    }
    for _ in 0..wanted.div_ceil(2) {
        let mut frame = [0.; 2];
        for share in shares {
            let Some(sample) = source.next() else {
                return samples;
            };
            frame[0] += sample * share[0];
            frame[1] += sample * share[1];
        }
        samples.extend(frame.map(|sample| sample * gain));
    }
    samples
}

fn shares_of(decoder: &rodio::Decoder<'static, Media>) -> Vec<Share> {
    let layout = decoder
        .codec_params()
        .and_then(|params| params.channels.as_ref());
    shares(decoder.channels().get(), layout)
}

fn shares(channels: u16, layout: Option<&Channels>) -> Vec<Share> {
    if channels <= 2 {
        return Vec::new();
    }
    let count = usize::from(channels);
    let counted = Position::from_count(u32::from(channels));
    let positions = match layout {
        Some(Channels::Positioned(positions))
            if positions.iter().count() == count && Some(*positions) != counted =>
        {
            Some(*positions)
        }
        _ => match channels {
            5 => Some(FRONT | Position::REAR_LEFT | Position::REAR_RIGHT),
            7 => Some(
                FRONT
                    | Position::LFE1
                    | Position::REAR_CENTER
                    | Position::SIDE_LEFT
                    | Position::SIDE_RIGHT,
            ),
            _ => counted,
        },
    };
    let mut shares: Vec<Share> = positions
        .iter()
        .flat_map(|positions| positions.iter())
        .map(|position| share(position, count))
        .collect();
    shares.resize(count, [FRAC_1_SQRT_2; 2]);
    let side = |side: usize| shares.iter().map(|share| share[side]).sum::<f32>();
    let most = side(0).max(side(1)).max(1.);
    shares
        .iter()
        .map(|share| share.map(|part| part / most))
        .collect()
}

fn share(position: Position, channels: usize) -> Share {
    match position {
        Position::FRONT_LEFT => [1., 0.],
        Position::FRONT_RIGHT => [0., 1.],
        Position::LFE1 if channels > 5 => [0., 0.],
        side if LEFT.contains(side) => [FRAC_1_SQRT_2, 0.],
        side if RIGHT.contains(side) => [0., FRAC_1_SQRT_2],
        _ => [FRAC_1_SQRT_2; 2],
    }
}

#[cfg(test)]
mod tests {
    use symphonia::core::codecs::audio::well_known::CODEC_ID_PCM_S24LE;

    use super::*;

    #[test]
    fn a_lossless_codec_comes_with_its_bit_depth() {
        let mut alac = AudioCodecParameters::new();
        alac.for_codec(CODEC_ID_ALAC);
        assert_eq!(Codec::of(&alac), None, "no cookie");
        let cookie = [0, 0, 16, 0, 0, 24, 40, 10, 14, 2, 0, 255];
        alac.with_extra_data(Box::new(cookie));
        assert_eq!(Codec::of(&alac), Some(Codec::Alac { depth: 24 }));

        let mut pcm = AudioCodecParameters::new();
        pcm.for_codec(CODEC_ID_PCM_S24LE).with_bits_per_sample(24);
        assert_eq!(Codec::of(&pcm), Some(Codec::Pcm { depth: 24 }));
    }

    #[test]
    fn every_surround_layout_folds_to_both_sides_without_clipping() {
        assert!(shares(1, None).is_empty());
        assert!(shares(2, None).is_empty());
        for channels in 3..=8 {
            let shares = shares(channels, None);
            assert_eq!(shares.len(), usize::from(channels));
            for side in 0..2 {
                let whole: f32 = shares.iter().map(|share| share[side]).sum();
                assert!(whole > 0.5 && whole <= 1.0001, "{channels}: {whole}");
            }
        }

        let [left, right, voice, bass, behind, _] = shares(6, None)[..] else {
            panic!("six channels");
        };
        assert_eq!(left, [right[1], 0.]);
        assert!(voice[0] == voice[1] && voice[0] > left[0] * 0.7);
        assert_eq!(bass, [0., 0.]);
        assert!(behind[0] > 0. && behind[1] == 0.);

        for channels in [5u16, 7] {
            let counted = Position::from_count(u32::from(channels)).map(Channels::Positioned);
            let [.., left, right] = shares(channels, counted.as_ref())[..] else {
                panic!("{channels} channels");
            };
            assert!(left[0] > 0., "{channels}: {left:?}");
            assert_eq!((left[1], right), (0., [0., left[0]]), "{channels}");
        }

        let four = Position::FRONT_LEFT
            | Position::FRONT_RIGHT
            | Position::REAR_LEFT
            | Position::REAR_RIGHT;
        let shares = shares(4, Some(&Channels::Positioned(four)));
        assert!(shares[2][0] > 0. && shares[2][1] == 0.);
        assert!(shares[3][0] == 0. && shares[3][1] > 0.);
    }
}

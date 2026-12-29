use anyhow::{Context as _, Result, ensure};

pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub fn at(&self) -> usize {
        self.at
    }

    pub fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        ensure!(count <= self.left(), "the file ends too early");
        let taken = &self.bytes[self.at..self.at + count];
        self.at += count;
        Ok(taken)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().context("cannot read a number")
    }

    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.array()?))
    }

    pub fn size(&mut self) -> Result<usize> {
        usize::try_from(self.u64()?).context("a size does not fit this computer")
    }

    pub fn varint(&mut self) -> Result<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let [byte] = self.array()?;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok(value);
            }
        }
        anyhow::bail!("a number has no end")
    }
}

pub enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Float(f32),
}

pub fn field<'a>(reader: &mut Reader<'a>) -> Result<Option<(u64, Field<'a>)>> {
    if reader.left() == 0 {
        return Ok(None);
    }
    let tag = reader.varint()?;
    let value = match tag & 7 {
        0 => Field::Number(reader.varint()?),
        1 => Field::Bytes(reader.take(8)?),
        2 => {
            let length = usize::try_from(reader.varint()?).context("a field is too long")?;
            Field::Bytes(reader.take(length)?)
        }
        5 => Field::Float(reader.f32()?),
        kind => anyhow::bail!("unknown field kind {kind}"),
    };
    Ok(Some((tag >> 3, value)))
}

members-title = Anggota
members-empty = Mulai atau bergabung dengan Sesi untuk melihat siapa saja yang sedang mendengarkan bersama Anda
members-picked = Mengantrekan lagu yang sedang diputar

# login
login-restoring = Memeriksa sesi yang tersimpan…
login-authorizing = Menunggu otorisasi di peramban…
login-browser-confirmed = Berhasil masuk. Anda dapat kembali ke Tafla.
login-signed-in = Masuk sebagai { $name }
login-failed-title = Gagal masuk
login-window-title = Masuk ke { $provider }
login-problem-region = Spotify tidak mendukung sesi dari wilayah tempat Anda berada saat ini. Masuk dari negara asal Anda, atau ubah pengaturan negara di akun Spotify Anda.
login-problem-credentials = Sesi tersimpan untuk layanan ini sudah tidak berlaku. Masuk kembali untuk melanjutkan.
login-problem-password = Server tidak menerima nama pengguna dan kata sandi tersebut. Periksa kembali dan coba lagi.
login-problem-server = Tafla tidak dapat terhubung ke server itu. Periksa alamat dan port, pastikan server berjalan, dan untuk alamat https, pastikan sertifikatnya tepercaya.
login-problem-network = Tafla tidak dapat terhubung ke layanan musik. Periksa koneksi internet Anda dan coba lagi.
login-problem-blocked = Layanan musik menolak koneksi dari jaringan Anda. Jika Anda memakai VPN, coba server lain atau matikan VPN.
login-problem-cancelled = Proses masuk tidak disetujui di peramban, atau waktunya habis. Mulai lagi untuk menyelesaikan.
login-problem-refused = Spotify menolak permintaan masuk. Tunggu beberapa saat dan coba lagi.
login-problem-window = Jendela masuk tidak dapat dibuka. Jendela ini memerlukan Microsoft Edge WebView2. Instal atau perbarui WebView2 dari situs web Microsoft, atau pilih menempelkan cookie secara manual.
login-problem-premium = Tafla memerlukan akun Spotify Premium untuk streaming. Akun ini tidak memiliki langganan Premium. Masuk dengan akun Premium untuk melanjutkan.
login-problem-subscription = Tidak ada langganan aktif pada Apple ID ini.
login-subscription-check = Periksa Apple Music
login-sign-in = Masuk dengan { $provider }
login-connect-cookies = Tempel cookie manual
login-cookie-open = Buka { $provider }
login-cookie-submit = Lanjutkan
login-cookie-hint = Tempel header Cookie permintaan di sini
login-cookie-step-1 = Buka music.youtube.com dan pastikan Anda sudah masuk. Jendela penyamaran (incognito) paling baik digunakan.
login-cookie-step-2 = Tekan F12, buka tab Network, lalu muat ulang halaman.
login-cookie-step-3 = Pilih permintaan apa pun yang bernama "browse" atau "next".
login-cookie-step-4 = Di bagian Headers, cari Cookie di bawah Request Headers, klik kanan, lalu salin nilainya.
login-cookie-step-note = Pastikan untuk menempel seluruh nilainya, termasuk SAPISID dan __Secure-3PAPISID.
login-cookie-header-title = Tempel cookie { $provider } Anda untuk menyelesaikan proses masuk
login-cookie-apple-step-3 = Pilih permintaan apa pun ke { $site }.
login-cookie-apple-note = Pastikan untuk menempel seluruh nilainya, termasuk { $cookie }.
login-cookie-named-title = Tempel cookie { $provider } Anda untuk menyelesaikan proses masuk
login-cookie-named-hint = Tempel nilai cookie di sini
login-cookie-named-step-1 = Buka { $site } dan pastikan Anda sudah masuk.
login-cookie-named-step-2 = Tekan F12, lalu buka tab Storage di Firefox atau tab Application di Chrome.
login-cookie-named-step-3 = Buka Cookies, pilih { $site }, lalu cari cookie bernama { $cookie }.
login-cookie-named-step-4 = Klik dua kali nilainya, lalu salin.
login-cookie-named-note = Nilai { $cookie } saja sudah cukup. Seluruh header Cookie yang disalin dari tab Network juga bisa digunakan.
login-guest-title = Mode Tamu
login-guest-use = Gunakan Mode Tamu
login-device-code = Masukkan kode ini di { $url }
login-server-title = Hubungkan ke server Subsonic Anda
login-server-detail = Navidrome, Gonic, atau server OpenSubsonic apa pun.
login-server-hint = https://music.contoh.com
login-jellyfin-title = Hubungkan ke Jellyfin
login-jellyfin-detail = Masuk dengan akun Jellyfin Anda.
login-quick-connect = Masuk dengan Quick Connect
login-username-hint = Nama pengguna
login-password-hint = Kata sandi
login-server-submit = Masuk
login-server-edit-title = Edit server
login-password-keep = Biarkan kosong untuk tetap memakai kata sandi saat ini.
login-connection-name = Nama
login-connection-name-hint = Server rumah
login-account-title = Pilih akun
login-account-detail = Sesi ini terhubung ke lebih dari satu akun Google. Pilih akun yang ingin digunakan Tafla.
login-profile-title = Pilih profil
login-profile-detail = Akun ini memiliki lebih dari satu profil. Pilih profil yang akan digunakan Tafla.
login-server-pick-title = Pilih server
login-server-pick-detail = Akun Plex ini dapat memakai lebih dari satu server. Pilih server yang akan digunakan Tafla untuk memutar musik.
login-library-title = Pilih pustaka musik
login-library-detail = Server ini memiliki lebih dari satu pustaka musik. Pilih pustaka yang akan ditampilkan Tafla.
login-choose-title = Masuk ke { $provider }
login-choose-detail = Pilih cara untuk masuk ke { $provider }.
login-providers = Layanan musik
login-welcome-title = Selamat datang di Tafla
login-welcome-detail = Anda dapat menambahkan layanan lain nanti di Pengaturan.
login-headline = Semua musik Anda
login-spotify-detail = Hubungkan akun Spotify Premium Anda. Proses masuk terbuka di peramban, di halaman milik Spotify sendiri.
login-connect-spotify = Hubungkan Spotify
login-other-services = Layanan lain
login-or = atau
login-offline-title = Offline
login-offline-use = Lanjutkan offline

# album and playlist pages

# artist page
artist-eyebrow = Artis
artist-monthly-listeners = { $count ->
   *[other] { $value } pendengar bulanan
}
artist-followers = { $count ->
   *[other] { $value } pengikut
}
artist-popular = Populer
artist-popular-empty = Belum ada lagu yang tersedia dari artis ini
artist-favorite-songs = Lagu-lagu favorit Anda
artist-favorite-songs-count = { $count ->
   *[other] { $count } lagu di Favorit Anda
}
artist-releases = Rilisan
artist-filter-all = Semua
artist-filter-singles = Single
artist-filter-eps = EP
artist-appears-on = Tampil di
album-also-like = Anda mungkin juga suka
album-label = ℗ { $label }

# user profile page
user-eyebrow = Profil
user-followers = { $count ->
   *[other] { $value } pengikut
}
user-following = { $count ->
   *[other] { $value } mengikuti
}
user-follow = Ikuti
user-followed = Mengikuti
user-unfollow = Berhenti mengikuti
user-playlists = Playlist publik
user-playlists-empty = Belum ada playlist publik

# home page
home-greeting-morning = Selamat pagi
home-greeting-afternoon = Selamat siang
home-greeting-evening = Selamat malam
home-quick-picks = Pilihan cepat
home-quick-picks-empty = Sukai beberapa lagu dan rekomendasinya akan muncul di sini
home-recently-added = Baru ditambahkan
home-newest-releases = Rilisan terbaru
home-recently-played = Baru diputar
home-suggested = Lagu untuk dijelajahi
home-most-played = Paling sering diputar
home-favorite-albums = Album favorit
home-artists = Artis
home-collection-albums = Album dari koleksi Anda

# powerbar (quick search)
powerbar-title = Pencarian cepat
powerbar-open = Buka
powerbar-song = Buka lagu
powerbar-mine = Di koleksi Anda
powerbar-others = Di { $name }

# search page
search-placeholder = Apa yang ingin Anda dengarkan?
search-browse = Jelajahi
search-submit = Cari
search-open-link = Buka tautan di Tafla
search-recent = Pencarian terbaru
search-forget = Hapus dari riwayat
genre-empty = Belum ada yang bisa ditampilkan di sini
search-best-match = Hasil teratas
search-no-matches = Tidak ada hasil yang cocok
search-results = Hasil pencarian
search-artists = Artis
search-albums-playlists = Album & playlist
search-songs-stations = Lagu & stasiun radio
search-services = Layanan dalam hasil ini
search-also-on = Ada juga di { $name }
search-plays-from = Diputar dari { $name }
search-services-all = Semua
search-service-count = { $name } · { $count }
search-service-asking = Mencari di { $name }…
search-service-waiting = Masih mencari…
search-service-found = { $name }: { $count ->
    [0] tidak ditemukan apa pun
   *[other] { $count } hasil
}
search-service-lost = { $name } tidak dapat dihubungi saat ini. Tekan untuk mencoba lagi
search-service-checked = { $name } ingin memastikan Anda manusia. Tekan untuk melakukan pemeriksaan
search-tag = { $kind } ·
search-saved = { $count ->
   *[other] { $count } lagu di Koleksi
}

# song page
song-eyebrow = Lagu
song-view-album = Lihat album
song-album-artist = Artis album
song-position = Posisi
song-label = Label
song-credits = Kredit
song-performed-by = Dibawakan oleh
song-tempo = Tempo
song-language = Bahasa
song-explicit = Eksplisit
song-local = File lokal
artist-about = Tentang artis
artist-about-fallback = Jelajahi lagu populer dan rilisan dari artis ini.
artist-about-open = Buka profil artis
song-copyright = © { $notice }
track-row-name = { $title } oleh { $artists }

# tags
tags-edit-title = Edit tag
tags-sheet-song = Lagu
tags-sheet-album = Album
tags-sheet-details = Detail
tags-title = Judul
tags-artist = Artis
tags-artists = Artis
tags-add-artist = Tambah artis
tags-remove-artist = Hapus artis ini
tags-track = Nomor trek
tags-track-total = Jumlah trek dalam rilisan
tags-disc = Nomor disk
tags-disc-total = Jumlah disk dalam rilisan
tags-album = Album
tags-album-artist = Artis album
tags-year = Tahun
tags-genre = Genre
tags-composer = Komposer
tags-publisher = Penerbit
tags-isrc = ISRC
tags-comment = Komentar
tags-keep-dates = Pertahankan tanggal file

album-disc = Disk { $number }
powerbar-queue = Antrekan
tags-album-artists = Artis album

login-subsonic-hint = Untuk Navidrome, Gonic, dan server OpenSubsonic lainnya.
folder-empty = Folder ini kosong
folder-missing = Folder ini tidak lagi ada di koleksi Anda
release-countdown-heading = Hitung mundur rilisan
release-countdown-left =
    Rilis dalam { $days ->
       *[other] { $days } hari
    }, { $hours ->
       *[other] { $hours } jam
    }, { $minutes ->
       *[other] { $minutes } menit
    }, dan { $seconds ->
       *[other] { $seconds } detik
    }
release-countdown-days = { $count ->
       *[other] Hari
    }
release-countdown-hours = { $count ->
       *[other] Jam
    }
release-countdown-minutes = { $count ->
       *[other] Menit
    }
release-countdown-seconds = { $count ->
       *[other] Detik
    }
album-more-by = Lainnya dari { $artist }
album-similar-artists = Artis serupa
album-disc-work = Disk { $number } · { $work }
album-other-tracks = Lagu lainnya
genre-featured = Unggulan
song-credits-performance = Penampil
song-credits-writing = Komposisi & lirik
song-credits-production = Produksi & teknik suara
song-credits-sources = Sumber
song-role-main-artist = Artis utama
song-role-featured-artist = Artis tamu
song-role-performer = Penampil
song-role-remixer = Remixer
song-role-actor = Aktor
song-role-conductor = Konduktor
song-role-orchestra = Orkestra
song-role-composer = Komposer
song-role-lyricist = Penulis lirik
song-role-writer = Penulis
song-role-arranger = Pengaransemen
song-role-producer = Produser
song-role-co-producer = Ko-produser
song-role-mixing-engineer = Teknisi mixing
song-role-mastering-engineer = Teknisi mastering
song-role-recording-engineer = Teknisi rekaman
song-role-engineer = Teknisi suara
song-role-publisher = Penerbit
song-role-assistant-engineer = Asisten teknisi
song-role-executive-producer = Produser eksekutif
song-role-vocalist = Vokal
song-role-background-vocalist = Vokal latar
song-role-programmer = Pemrograman
song-role-soloist = Solois
song-role-choir = Paduan suara
song-role-chorus-master = Pemimpin paduan suara
song-role-concertmaster = Konsermaster
releases-eyebrow = Dari artis yang Anda ikuti
releases-checking = Memeriksa { $done } dari { $total } artis
releases-filters = Jenis rilisan
releases-filter-albums = Album
releases-filter-singles = Single dan EP
releases-filter-compilations = Kompilasi
releases-filter-appears-on = Tampil di
releases-empty = Tidak ada rilisan dari artis yang Anda ikuti pada periode ini.
releases-no-artists = Ikuti artis untuk melihat rilisan baru mereka di sini.
releases-filtered = Tidak ada rilisan dengan jenis ini.
releases-not-loaded = Rilisan baru tidak dapat dimuat.
releases-load-more = Muat lebih banyak
releases-this-week = Minggu ini
releases-last-week = Minggu lalu
releases-month = { $month ->
    [1] Januari
    [2] Februari
    [3] Maret
    [4] April
    [5] Mei
    [6] Juni
    [7] Juli
    [8] Agustus
    [9] September
    [10] Oktober
    [11] November
   *[12] Desember
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Layanan ini belum mendukung Rilisan Baru.
releases-guest = Rilisan Baru tidak tersedia dalam mode tamu. Tanpa akun yang masuk, Tafla tidak dapat melihat artis mana yang Anda ikuti.
releases-offline = Hubungkan kembali untuk menyelesaikan pemuatan rilisan baru.
releases-incomplete = Rilisan beberapa artis tidak dapat dimuat.

statistics-title = Statistik Anda
statistics-periods = Periode
statistics-period-week = Minggu
statistics-period-month = Bulan
statistics-period-year = Tahun
statistics-period-all = Sepanjang waktu
statistics-listened-week = Waktu mendengarkan minggu ini
statistics-listened-month = Waktu mendengarkan bulan ini
statistics-listened-year = Waktu mendengarkan tahun ini
statistics-listened-all = Total waktu mendengarkan
statistics-hours = { $hours } jam { $minutes } mnt
statistics-minutes = { $minutes } mnt
statistics-more = { $time } lebih banyak daripada periode yang sama { $period ->
    [week] minggu lalu
    [month] bulan lalu
   *[year] tahun lalu
}
statistics-less = { $time } lebih sedikit daripada periode yang sama { $period ->
    [week] minggu lalu
    [month] bulan lalu
   *[year] tahun lalu
}
statistics-same = Setara dengan periode yang sama { $period ->
    [week] minggu lalu
    [month] bulan lalu
   *[year] tahun lalu
}
statistics-plays = { $count ->
   *[other] pemutaran
}
statistics-songs = { $count ->
   *[other] lagu berbeda
}
statistics-peak = Saat Anda paling banyak mendengarkan
statistics-chart-days = Waktu mendengarkan per hari
statistics-chart-months = Waktu mendengarkan per bulan
statistics-chart-hours = Waktu mendengarkan menurut jam dalam sehari
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Artis paling sering diputar
statistics-top-songs = Lagu paling sering diputar
statistics-top-albums = Album paling sering diputar
statistics-empty = Belum cukup untuk dihitung
statistics-empty-detail = Dengarkan beberapa lagu, lalu artis, lagu, dan album favorit Anda akan muncul di sini.
statistics-not-loaded = Statistik tidak dapat dimuat.
statistics-note = Statistik ini menghitung lagu yang Anda putar di Tafla. Pemutaran di perangkat lain hanya dihitung selama Tafla terbuka.
statistics-note-since = { statistics-note } Dihitung sejak { $date }.
statistics-estimated = Waktu mendengarkan hingga { $date } diperkirakan dari riwayat pemutaran Anda.
statistics-earlier = Sebelumnya
statistics-later = Berikutnya
statistics-listened = Waktu mendengarkan
statistics-listened-range = Waktu mendengarkan: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } lebih banyak daripada { $period ->
    [week] minggu
    [month] bulan
   *[year] tahun
} sebelumnya
statistics-less-before = { $time } lebih sedikit daripada { $period ->
    [week] minggu
    [month] bulan
   *[year] tahun
} sebelumnya
statistics-same-before = Setara dengan { $period ->
    [week] minggu
    [month] bulan
   *[year] tahun
} sebelumnya
statistics-share = { $percent }% dari { $period ->
    [week] total seminggu
    [month] total sebulan
    [year] total setahun
   *[all] semua yang Anda dengarkan
}
statistics-back = Kembali ke seluruh periode
statistics-back-hours = Kembali ke semua jam
statistics-day-ahead = Hari itu belum tiba
statistics-month-ahead = Bulan itu belum tiba
statistics-quiet = Sepi di sini
statistics-quiet-day = Tidak ada yang diputar pada hari itu.
statistics-quiet-then = Tidak ada yang diputar waktu itu.
statistics-quiet-hour = Tidak ada yang diputar pada jam ini.
statistics-quiet-yet = Belum ada yang diputar. Putar sesuatu, nanti akan muncul di sini.
statistics-open-history = Membuka riwayat pemutaran Anda
statistics-show-songs = Menampilkan seluruh peringkat lagu
statistics-open-day = Menampilkan hari itu
statistics-order = Urutan
statistics-order-plays = Pemutaran
statistics-order-time = Waktu
statistics-long-artists = Artis yang paling lama Anda dengarkan
statistics-long-songs = Lagu yang paling lama Anda dengarkan
statistics-long-albums = Album yang paling lama Anda dengarkan
statistics-show-all = Tampilkan semua ({ $count })
statistics-play-top = Putar { $count } teratas
statistics-save = Simpan sebagai playlist
statistics-days = { $count ->
   *[other] { $count } hari
}
statistics-streak = berturut-turut dengan musik, rekor Anda { $longest }
statistics-streak-record = berturut-turut dengan musik, itu rekor Anda!
statistics-streak-longest = berturut-turut adalah rentetan musik terpanjang Anda
statistics-busiest = Hari Anda paling banyak mendengarkan: { $time }
statistics-newcomers = { $count ->
   *[other] artis yang baru pertama kali Anda dengar
}

members-listens-on = { $name }, mendengarkan di { $service }

participants-title = Peserta
participants-open = Tampilkan peserta
participants-two = { $first } dan { $second }
participants-more = { $first }, { $second }, dan { $others } lainnya
participants-you = { $name } (Anda)
participants-creator = Pembuat
participants-contributor = Kontributor
participants-viewer = Dapat mendengarkan
participants-added = { $count ->
    [0] Belum menambahkan lagu
   *[other] { $count } lagu
}
participants-profile = Buka profil
participants-incomplete = Orang yang belum menambahkan apa pun mungkin tidak tercantum di sini.
participants-open-in = Buka di { $service }
playlist-invite = Salin tautan undangan
playlist-leave = Keluar dari playlist

challenge-window-title = Tunjukkan ke { $provider } bahwa Anda bukan robot

artist-playlists = Playlist

song-on-album = Di { $album }

song-similar = Lainnya yang serupa

song-waveform = Bentuk gelombang

song-yours = Milik Anda

song-yours-plays = { $count ->
    [1] Diputar sekali
   *[other] Diputar { $count } kali
}

song-yours-liked = Disukai pada { $date }

song-yours-playlists = { $count ->
   *[other] Di playlist Anda
}

song-show-in-folder = Tampilkan di folder

song-streams-count = { $count ->
   *[other] { $shown } pemutaran
}

song-description = Deskripsi

song-fans = Penggemar

song-fans-boards = Papan penggemar

song-fans-top = Teratas

song-fans-first = Pertama

song-fans-top-caption = Paling sering memutarnya

song-fans-first-caption = Paling sering memutarnya dalam { $days ->
    [1] hari pertama
   *[other] { $days } hari pertama
}

song-fan-plays = { $count ->
   *[other] { $shown } pemutaran
}

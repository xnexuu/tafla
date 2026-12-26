# track menu
menu-new-playlist = Playlist baru
menu-remove-copies-from-playlist = { $count ->
    [1] Hapus { $count } salinan dari playlist
   *[other] Hapus semua { $count } salinan dari playlist
}
menu-import-playlist = Impor playlist…
menu-no-playlists = Tidak ada playlist
menu-search-playlists = Cari playlist
menu-save-library = Koleksi
menu-add-to-library = Tambahkan ke Favorit
menu-remove-from-library = Hapus dari Favorit
menu-side-like = Tambahkan ke favorit di { $name }
menu-side-unlike = Hapus dari favorit Anda di { $name }
menu-remove-tracks-from-playlist = { $count ->
   *[other] Hapus { $count } lagu dari playlist
}
menu-remove-tracks-from-history = { $count ->
   *[other] Hapus { $count } lagu dari riwayat
}
menu-download = Unduh
menu-remove-download = Hapus unduhan
menu-downloading = Mengunduh. Klik untuk berhenti
menu-start-radio = Mulai radio
menu-go-to-album = Buka album
menu-go-to-artist = Buka artis
menu-go-to-playlist = Buka playlist
menu-view-details = Lihat detail
menu-open-in-apple-music = Buka di Apple Music
menu-copy-link = Salin tautan
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = Terbuka di layanan apa pun melalui sono.rs
menu-copy-local-path = Lokasi file
menu-select-all = Pilih semua
menu-remove-from-queue = Hapus dari antrean
menu-export-playlist = Ekspor playlist…
menu-add-playlist-to-library = Simpan ke Koleksi
menu-remove-playlist-from-library = Hapus dari Koleksi
menu-make-playlist-public = Jadikan publik
menu-make-playlist-private = Jadikan privat
menu-play-artist = Putar artis

# playlist editor
menu-copy-link-none = Item ini tidak memiliki tautan untuk dibagikan
menu-copy-link-local = Artis dan playlist lokal tidak memiliki tautan
menu-play-next = { $count ->
    [1] Putar berikutnya
   *[other] Putar { $count } lagu ini berikutnya
}
menu-add-to-queue = { $count ->
    [1] Tambahkan ke antrean
   *[other] Tambahkan { $count } lagu ke antrean
}
menu-play-last = { $count ->
    [1] Putar terakhir
   *[other] Putar { $count } lagu ini paling akhir
}
menu-delete-track-files = { $count ->
    [1] Hapus file lagu
   *[other] Hapus { $count } file lagu
}
menu-add-to-playlist = { $count ->
    [1] Tambahkan ke playlist
   *[other] Tambahkan { $count } lagu ke playlist
}

# smart rules
smart-rules-create-title = Playlist pintar baru
smart-rules-edit-title = Aturan pintar
smart-rules-loading = Membaca aturan dari server…
smart-rules-saving = Menyimpan…
smart-rules-failed-title = Aturan tidak dapat dibaca
smart-rules-match-all = Cocokkan semua
smart-rules-match-any = Cocokkan salah satu
smart-rules-match-toggle = Cocokkan semua aturan ini, atau salah satunya
smart-rules-of-following = dari yang berikut ini
smart-rules-add-condition = Tambahkan kondisi
smart-rules-add-group = Tambahkan grup
smart-rules-remove-group = Hapus grup ini
smart-rules-remove-condition = Hapus aturan ini
smart-rules-empty-group = Belum ada aturan di sini
smart-rules-field = Bidang
smart-rules-operator = Operator
smart-rules-value-placeholder = Nilai
smart-rules-range-and = dan
smart-rules-true = Ya
smart-rules-false = Tidak
smart-rules-unknown-note = Tetap seperti yang dikirim server
smart-rules-synced-title = Playlist ini disinkronkan dari sebuah file
smart-rules-synced-message = Pemindaian berikutnya dapat menimpa pengeditan yang dilakukan di sini.
smart-rules-sort-label = Urutkan berdasarkan
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = Tanpa arah
smart-rules-order-asc = Menaik
smart-rules-order-desc = Menurun
smart-rules-order-toggle = Arah penyortiran
smart-rules-limit-label = Batas
smart-rules-limit-placeholder = Semua yang cocok
smart-rules-problem-empty-group = Grup ini tidak berisi aturan apa pun
smart-rules-problem-missing-field = Kondisi ini tidak menyebutkan bidang apa pun
smart-rules-problem-range = Rentang memerlukan batas bawah dan batas atas
smart-rules-problem-days = Jumlah hari memerlukan angka
smart-rules-problem-playlist = Aturan playlist memerlukan sebuah playlist
smart-rules-problem-truth = Aturan memerlukan nilai kebenaran
smart-rules-problem-compared = Nilai tidak sesuai dengan aturan
smart-rules-problem-boolean = Bidang boolean memerlukan nilai kebenaran
smart-rules-problem-bad-order = Urutannya adalah asc atau desc

# playlist editor
playlist-name-placeholder = Nama playlist
playlist-create-title = Buat playlist
playlist-create-shelf = Simpan ke
playlist-edit-title = Edit playlist
playlist-cover-choose = Pilih gambar
playlist-cover-remove = Hapus sampul
playlist-cover-unopenable = Tafla tidak bisa membuka file ini
playlist-cover-too-large = Gambar ini lebih besar dari 40 MB
playlist-cover-not-a-picture = File ini bukan gambar JPEG, PNG, atau WebP

# cover viewer
playlist-delete-title = Hapus playlist
playlist-again-title = Tambahkan lagi?
playlist-again-confirm = Lagu ini sudah ada di “{ $name }”. Tetap tambahkan?
playlist-again-add = Tetap tambahkan

# confirm

# cover viewer
cover-view = Lihat sampul
cover-zoom-in = Perbesar
cover-zoom-out = Perkecil
cover-zoom-fit = Sesuaikan dengan jendela

# confirm
confirm-delete-track-files-title = Hapus file lagu?
confirm-delete-track-files = { $count ->
   *[other] { $count } file akan dihapus permanen dari disk. Tindakan ini tidak dapat dibatalkan.
    }
confirm-uninstall-widevine-title = Copot modul Widevine?
confirm-uninstall-widevine = Tafla akan menghapus salinan yang diunduhnya dari Google. { -protected-tracks } tidak dapat diputar sampai modul diunduh lagi.
confirm-remove-soloist-title = Hapus Soloist?
confirm-remove-soloist = Tafla akan menghapus program Soloist, kunci API Anda, dan data masuknya. Spotify akan kembali ke pemutar bawaan.
confirm-remove-downloads-title = Hapus semua unduhan?
confirm-remove-downloads = Semua lagu yang Anda unduh dari semua layanan akan dihapus dari komputer ini. Lagu-lagu itu akan di-stream lagi sampai Anda mengunduhnya kembali.
confirm-delete-named = Hapus “{ $name }”? Tindakan ini tidak dapat dibatalkan.
confirm-open-website-title = Buka situs web?
confirm-open-website = { $url } akan dibuka di peramban Anda.
confirm-continue = Lanjutkan
confirm-leave-playlist-title = Keluar dari playlist ini?
confirm-leave-playlist = Anda tidak lagi berpartisipasi di “{ $name }”. Anda hanya bisa kembali jika ada yang mengundang Anda lagi.
confirm-remove-copies-title = Hapus semua salinan?
confirm-remove-copies = { $count ->
    [1] { $count } salinan akan dihapus dari playlist, bukan hanya yang Anda pilih.
   *[other] Semua { $count } salinan lagu yang Anda pilih akan dihapus dari playlist, bukan hanya yang dipilih.
}
confirm-remove-copies-all = Hapus semua
confirm-discard-theme-title = Buang tema yang belum disimpan?
confirm-discard-theme = Perubahan Anda pada “{ $name }” akan hilang.

# copying a playlist to another service
menu-copy-to-service = Salin ke layanan lain
transfer-title = Salin ke layanan lain
transfer-choose = Ke mana “{ $name }” akan disalin? Tafla mencari setiap lagu di sana dan menampilkan hasilnya sebelum membuat apa pun.
transfer-no-targets = Masuk ke layanan lain terlebih dahulu, atau tambahkan folder musik. Menyalin ke Deezer belum bisa dilakukan.
transfer-accounts = Kelola akun
transfer-opening = Menyiapkan…
transfer-looking = Mencari lagu dari “{ $name }” ({ $service })
transfer-copying = Menambahkan lagu ke “{ $name }” ({ $service })
transfer-progress = { $done } dari { $all }
transfer-slowed = { $service } meminta jeda, jadi Tafla menunggu sebentar.
transfer-all = Semua { $count }
transfer-found = Ditemukan { $count }
transfer-unsure = Meragukan { $count }
transfer-missing = Tidak ditemukan { $count }
transfer-left-out = Dilewati { $count }
transfer-filter = Lagu yang ditampilkan
transfer-name = Nama playlist baru
transfer-review = Periksa lagu-lagunya sebelum “{ $name }” disalin ({ $service }). Playlist Anda tidak berubah.
transfer-private = Playlist baru akan bersifat privat.
transfer-visibility = Tafla tidak dapat mengatur siapa yang dapat melihat playlist di { $service }, jadi periksalah di sana setelahnya.
transfer-single = Lagu yang berulang hanya dimasukkan sekali di sana.
transfer-limit = Playlist di { $service } memuat paling banyak { $count } lagu, jadi hanya { $count } lagu pertama yang masuk.
transfer-unsure-note = { $count ->
   *[other] { $count } lagu yang meragukan tidak ikut disalin kecuali Anda menerimanya.
}
transfer-accept-unsure = Terima semua yang meragukan
transfer-create = { $count ->
   *[other] Buat playlist berisi { $count } lagu
}
transfer-accept = Gunakan lagu ini
transfer-other = Pilih padanan lain
transfer-leave-out = Lewati
transfer-bring-back = Kembalikan
transfer-nothing = Tidak ditemukan
transfer-unchecked = Tidak dapat diperiksa
transfer-skipped = Dilewati
transfer-doubt-title = judul berbeda?
transfer-doubt-artist = artis berbeda?
transfer-doubt-guest = artis tamu berbeda?
transfer-doubt-version = versi berbeda?
transfer-doubt-length = durasi berbeda
transfer-doubt-explicit = bersih atau eksplisit?
transfer-picker = Pilih padanan untuk “{ $name }”
transfer-search-placeholder = Cari berdasarkan artis dan judul
transfer-search = Cari
transfer-search-empty = Tidak ada yang ditemukan. Coba kata lain.
transfer-choices = Lagu yang ditemukan
transfer-choose-this = Pilih
transfer-chosen = Dipilih
transfer-back = Kembali ke daftar
transfer-hide = Lanjutkan di latar belakang
transfer-stop = Hentikan
transfer-continue = Lanjutkan
transfer-end = Akhiri di sini
transfer-paused-busy = { $service } tidak menerima permintaan lagi untuk saat ini. Tunggu beberapa menit, lalu lanjutkan.
transfer-paused-offline = { $service } tidak dapat dijangkau. Periksa koneksi Anda, lalu lanjutkan.
transfer-paused-signed-out = { $service } meminta Anda masuk kembali. Lakukan di pengaturan, lalu lanjutkan.
transfer-paused-refused = { $service } menolak permintaan terakhir, jadi Tafla berhenti.
transfer-paused-empty = Tidak ada lagu untuk disalin di sini.
transfer-paused-stopped = Anda menghentikan penyalinan.
transfer-paused-interrupted = Tafla ditutup sebelum penyalinan selesai.
transfer-kept = { $done } dari { $all } lagu sudah ada di “{ $name }”. Jika dilanjutkan, hanya sisanya yang ditambahkan, tanpa ada yang ganda.
transfer-done = { $count ->
   *[other] { $count } lagu disalin ke “{ $name }” ({ $service }).
}
transfer-refused = { $service } tidak menerima: { $songs }
transfer-refused-more = { $service } tidak menerima { $songs } dan { $count } lainnya
transfer-short = { $count ->
   *[other] { $service } menampilkan { $count } lagu lebih sedikit daripada yang ditambahkan Tafla. Periksa playlist di sana.
}
transfer-exposed = Tafla tidak dapat menjadikan playlist ini privat. Periksa siapa yang dapat melihatnya di { $service }.
transfer-open = Buka playlist

menu-playlist-from-folder = Playlist dari folder…
station-create = Stasiun baru
station-create-title = Stasiun radio baru
station-edit-title = Edit stasiun radio
station-delete-title = Hapus stasiun radio
station-name = Nama
station-name-placeholder = Nama stasiun
station-name-missing = Beri nama stasiun
station-address = Alamat streaming
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = Masukkan alamat yang dimulai dengan http:// atau https://
station-homepage = Situs web
station-homepage-placeholder = Opsional
station-cover = Logo
station-cover-placeholder = Alamat gambar, opsional
station-cover-choose = Pilih gambar
station-play = Putar
station-website = Buka situs web
station-copy-address = Salin alamat streaming
station-edit = Edit
station-remove = Hapus
stations-import = Impor stasiun
stations-export = Ekspor stasiun
menu-import-stations = Impor stasiun…
menu-export-stations = Ekspor stasiun…

menu-new-folder = Folder baru
menu-search-folders = Cari folder
menu-go-to-folder = Buka folder
menu-move-to-folder = Pindahkan ke folder
menu-folder-top = Tanpa folder
smart-rules-custom-field = Bidang khusus
smart-rules-custom-field-pick = Bidang khusus…
smart-rules-custom-field-placeholder = Nama tag
folder-name-placeholder = Nama folder
folder-create-title = Buat folder
folder-rename-title = Ubah nama folder
folder-delete-title = Hapus folder
folder-delete-confirm = Hapus “{ $name }”? Playlist di dalamnya tetap berada di koleksi Anda.
cover-copy-address = Salin alamat gambar

menu-repost = Repost

menu-unrepost = Hapus repost
menu-follow-person = Ikuti orang ini
menu-unfollow-person = Berhenti mengikuti orang ini
menu-follow-checking = Memeriksa apakah Anda mengikutinya…

menu-play-album = Putar album

menu-play-playlist = Putar playlist
menu-play-from = Putar dari
menu-find-copy = Cari di layanan lain
menu-play-station = Putar stasiun

confirm-delete-comment-title = Hapus komentar ini?

confirm-delete-comment = Komentar ini akan dihapus dari lagu untuk semua orang, dan tindakan ini tidak dapat dibatalkan.

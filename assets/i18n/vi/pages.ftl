members-title = Thành viên
members-empty = Bắt đầu hoặc tham gia một phiên nghe để xem ai đang nghe cùng bạn
members-picked = Đã thêm bài đang phát vào hàng đợi
members-listens-on = { $name }, đang nghe trên { $service }
participants-title = Người tham gia
participants-open = Hiện người tham gia
participants-two = { $first } và { $second }
participants-more = { $first }, { $second } và { $others } người khác
participants-you = { $name } (Bạn)
participants-creator = Người tạo
participants-contributor = Người đóng góp
participants-viewer = Có thể nghe
participants-added = { $count ->
    [0] Chưa thêm bài hát nào
   *[other] { $count } bài hát
}
participants-profile = Mở hồ sơ
participants-incomplete = Có thể thiếu những người chưa thêm bài hát nào.
participants-open-in = Mở trong { $service }
playlist-invite = Sao chép liên kết mời
playlist-leave = Rời danh sách phát

# login
login-restoring = Đang kiểm tra phiên đã lưu…
login-authorizing = Đang chờ cấp quyền trong trình duyệt…
login-browser-confirmed = Đã đăng nhập xong. Bạn có thể quay lại Tafla.
login-signed-in = Đã đăng nhập với tên { $name }
login-failed-title = Đăng nhập thất bại
login-window-title = Đăng nhập vào { $provider }
challenge-window-title = Chứng minh với { $provider } rằng bạn không phải là robot
login-problem-region = Spotify không mở phiên từ quốc gia bạn đang ở. Hãy đăng nhập từ quốc gia của bạn, hoặc đổi quốc gia trong tài khoản Spotify.
login-problem-credentials = Phiên đã lưu cho dịch vụ này không còn hợp lệ. Hãy đăng nhập lại để tiếp tục.
login-problem-password = Máy chủ không chấp nhận tên người dùng và mật khẩu đó. Hãy kiểm tra lại và thử lần nữa.
login-problem-server = Tafla không kết nối được với máy chủ đó. Hãy kiểm tra địa chỉ và cổng, máy chủ có đang chạy không, và với địa chỉ https, chứng chỉ của nó có được tin cậy không.
login-problem-network = Tafla không kết nối được với dịch vụ nhạc. Hãy kiểm tra kết nối internet và thử lại.
login-problem-blocked = Dịch vụ nhạc đang từ chối kết nối từ mạng của bạn. Nếu bạn dùng VPN, hãy thử máy chủ khác hoặc tắt VPN.
login-problem-cancelled = Yêu cầu đăng nhập chưa được chấp thuận trong trình duyệt hoặc đã hết thời gian. Hãy bắt đầu lại để hoàn tất.
login-problem-refused = Spotify đã từ chối đăng nhập. Hãy chờ một lát rồi thử lại.
login-problem-window = Không mở được cửa sổ đăng nhập. Cửa sổ này cần Microsoft Edge WebView2. Hãy cài đặt hoặc cập nhật WebView2 từ trang web của Microsoft, hoặc chọn dán cookie thủ công.
login-problem-premium = Tafla phát nhạc qua Spotify Premium, nhưng tài khoản này không có Premium. Hãy đăng nhập bằng tài khoản Premium để tiếp tục.
login-problem-subscription = Apple ID này không có gói đăng ký nào đang hoạt động.
login-subscription-check = Kiểm tra Apple Music
login-sign-in = Đăng nhập bằng { $provider }
login-connect-cookies = Dán cookie thủ công
login-cookie-open = Mở { $provider }
login-cookie-submit = Tiếp tục
login-cookie-hint = Dán header yêu cầu Cookie vào đây
login-cookie-step-1 = Mở music.youtube.com và đảm bảo bạn đã đăng nhập. Tốt nhất nên dùng cửa sổ ẩn danh.
login-cookie-step-2 = Nhấn F12, mở tab Network và tải lại trang.
login-cookie-step-3 = Chọn một yêu cầu bất kỳ có tên "browse" hoặc "next".
login-cookie-step-4 = Trong Headers, tìm Cookie trong mục Request Headers, nhấp chuột phải và sao chép giá trị.
login-cookie-step-note = Hãy dán toàn bộ giá trị, bao gồm cả SAPISID và __Secure-3PAPISID.
login-cookie-header-title = Dán cookie { $provider } để hoàn tất đăng nhập
login-cookie-apple-step-3 = Chọn một yêu cầu bất kỳ đến { $site }.
login-cookie-apple-note = Hãy dán toàn bộ giá trị, bao gồm cả { $cookie }.
login-cookie-named-title = Dán cookie { $provider } để hoàn tất đăng nhập
login-cookie-named-hint = Dán giá trị cookie vào đây
login-cookie-named-step-1 = Mở { $site } và đảm bảo bạn đã đăng nhập.
login-cookie-named-step-2 = Nhấn F12 và mở tab Storage trong Firefox, hoặc tab Application trong Chrome.
login-cookie-named-step-3 = Mở rộng Cookies, chọn { $site } và tìm cookie có tên { $cookie }.
login-cookie-named-step-4 = Nhấp đúp vào giá trị của cookie và sao chép.
login-cookie-named-note = Chỉ cần giá trị { $cookie } là đủ. Toàn bộ header Cookie sao chép từ tab Network cũng dùng được.
login-guest-title = Chế độ khách
login-guest-use = Dùng chế độ khách
login-device-code = Nhập mã này tại { $url }
login-server-title = Kết nối với máy chủ Subsonic của bạn
login-server-detail = Navidrome, Gonic hoặc bất kỳ máy chủ OpenSubsonic nào.
login-subsonic-hint = Dành cho Navidrome, Gonic và mọi máy chủ OpenSubsonic khác.
login-server-hint = https://music.example.com
login-jellyfin-title = Kết nối với Jellyfin
login-jellyfin-detail = Đăng nhập bằng tài khoản Jellyfin của bạn.
login-quick-connect = Đăng nhập bằng Quick Connect
login-username-hint = Tên người dùng
login-password-hint = Mật khẩu
login-server-submit = Đăng nhập
login-server-edit-title = Sửa máy chủ
login-password-keep = Để trống để giữ mật khẩu hiện tại.
login-connection-name = Tên
login-connection-name-hint = Máy chủ ở nhà
login-account-title = Chọn tài khoản
login-account-detail = Phiên này đã đăng nhập vào nhiều tài khoản Google. Hãy chọn tài khoản Tafla sẽ dùng.
login-profile-title = Chọn hồ sơ
login-profile-detail = Tài khoản này có nhiều hồ sơ. Hãy chọn hồ sơ Tafla sẽ dùng.
login-server-pick-title = Chọn máy chủ
login-server-pick-detail = Tài khoản Plex này có thể dùng nhiều máy chủ. Hãy chọn máy chủ Tafla sẽ phát nhạc.
login-library-title = Chọn thư viện nhạc
login-library-detail = Máy chủ này có nhiều thư viện nhạc. Hãy chọn thư viện Tafla sẽ hiển thị.
login-choose-title = Đăng nhập vào { $provider }
login-choose-detail = Chọn cách đăng nhập vào { $provider }.
login-providers = Dịch vụ nhạc
login-welcome-title = Chào mừng đến với Tafla
login-welcome-detail = Bạn có thể thêm dịch vụ khác sau trong Cài đặt.
login-headline = Tất cả nhạc của bạn
login-spotify-detail = Kết nối tài khoản Spotify Premium của bạn. Trang đăng nhập của chính Spotify sẽ mở trong trình duyệt.
login-connect-spotify = Kết nối Spotify
login-other-services = Dịch vụ khác
login-or = hoặc
login-offline-title = Ngoại tuyến
login-offline-use = Tiếp tục ngoại tuyến

# album and playlist pages

# playlist folder page
folder-empty = Thư mục này trống
folder-missing = Thư mục này không còn trong thư viện của bạn

# artist page
artist-eyebrow = Nghệ sĩ
artist-monthly-listeners = { $count ->
   *[other] { $value } người nghe hằng tháng
}
artist-followers = { $count ->
   *[other] { $value } người theo dõi
}
artist-popular = Phổ biến
artist-popular-empty = Chưa có gì để phát từ nghệ sĩ này
artist-favorite-songs = Bài hát yêu thích của bạn
artist-favorite-songs-count = { $count ->
   *[other] { $count } bài hát trong Yêu thích
}
artist-releases = Bản phát hành
release-countdown-heading = Đếm ngược đến ngày phát hành
release-countdown-left =
    Phát hành sau { $days ->
       *[other] { $days } ngày
    }, { $hours ->
       *[other] { $hours } giờ
    }, { $minutes ->
       *[other] { $minutes } phút
    } và { $seconds ->
       *[other] { $seconds } giây
    }
release-countdown-days = Ngày
release-countdown-hours = Giờ
release-countdown-minutes = Phút
release-countdown-seconds = Giây
artist-filter-all = Tất cả
artist-filter-singles = Đĩa đơn
artist-filter-eps = EP
artist-playlists = Danh sách phát
artist-appears-on = Xuất hiện trong
album-also-like = Có thể bạn cũng thích
album-more-by = Thêm từ { $artist }
album-similar-artists = Nghệ sĩ tương tự
album-label = ℗ { $label }
album-disc = Đĩa { $number }
album-disc-work = Đĩa { $number } · { $work }
album-other-tracks = Các bài hát khác

# user profile page
user-eyebrow = Hồ sơ
user-followers = { $count ->
   *[other] { $value } người theo dõi
}
user-following = { $count ->
   *[other] Đang theo dõi { $value }
}
user-follow = Theo dõi
user-followed = Đang theo dõi
user-unfollow = Bỏ theo dõi
user-playlists = Danh sách phát công khai
user-playlists-empty = Chưa có danh sách phát công khai nào
home-greeting-morning = Chào buổi sáng
home-greeting-afternoon = Chào buổi chiều
home-greeting-evening = Chào buổi tối

# home page
home-quick-picks = Lựa chọn nhanh
home-quick-picks-empty = Hãy thích vài bài hát và chúng sẽ xuất hiện ở đây
home-recently-added = Mới thêm gần đây
home-newest-releases = Bản phát hành mới nhất
home-recently-played = Mới phát gần đây
home-suggested = Bài hát để khám phá
home-most-played = Phát nhiều nhất
home-favorite-albums = Album yêu thích
home-artists = Nghệ sĩ
home-collection-albums = Album từ bộ sưu tập của bạn

# powerbar (quick search)
powerbar-title = Tìm kiếm nhanh
powerbar-open = Mở
powerbar-queue = Thêm vào hàng đợi
powerbar-song = Chuyển đến bài hát
powerbar-mine = Trong thư viện của bạn
powerbar-others = Trên { $name }

# search page
search-placeholder = Bạn muốn nghe gì?
search-browse = Duyệt
search-submit = Tìm kiếm
search-open-link = Mở liên kết trong Tafla
search-recent = Tìm kiếm gần đây
search-forget = Xóa khỏi lịch sử
genre-empty = Chưa có gì để hiển thị ở đây
genre-featured = Nổi bật
search-best-match = Kết quả phù hợp nhất
search-no-matches = Không có kết quả phù hợp
search-results = Kết quả
search-artists = Nghệ sĩ
search-albums-playlists = Album và danh sách phát
search-songs-stations = Bài hát và đài phát thanh
search-services = Dịch vụ trong các kết quả này
search-also-on = Cũng có trên { $name }
search-plays-from = Phát từ { $name }
search-services-all = Tất cả
search-service-count = { $name } · { $count }
search-service-asking = Đang tìm trên { $name }…
search-service-waiting = Vẫn đang tìm…
search-service-found = { $name }: { $count ->
    [0] không tìm thấy gì
   *[other] { $count } kết quả
}
search-service-lost = Hiện không thể kết nối tới { $name }. Nhấn để thử lại
search-service-checked = { $name } muốn chắc rằng bạn là người thật. Nhấn để xác minh
search-tag = { $kind } ·
search-saved =
    { $count ->
       *[other] { $count } bài hát trong Thư viện
    }

# song page
song-eyebrow = Bài hát
song-view-album = Xem album
song-on-album = Trong { $album }
song-similar = Tương tự bài này
song-waveform = Dạng sóng
song-yours = Của bạn
song-yours-plays = { $count ->
   *[other] Đã phát { $count } lần
}
song-yours-liked = Đã thích ngày { $date }
song-yours-playlists = Trong danh sách phát của bạn
song-show-in-folder = Hiện trong thư mục
song-album-artist = Nghệ sĩ album
song-streams-count = { $count ->
   *[other] { $shown } lượt nghe
}
song-description = Mô tả
song-position = Vị trí
song-label = Hãng đĩa
song-credits = Ghi công
song-performed-by = Trình bày bởi
song-credits-performance = Trình diễn
song-credits-writing = Sáng tác và lời
song-credits-production = Sản xuất và kỹ thuật
song-credits-sources = Nguồn
song-role-main-artist = Nghệ sĩ chính
song-role-featured-artist = Nghệ sĩ khách mời
song-role-performer = Nghệ sĩ trình diễn
song-role-remixer = Người phối lại
song-role-actor = Diễn viên
song-role-conductor = Nhạc trưởng
song-role-orchestra = Dàn nhạc
song-role-composer = Nhà soạn nhạc
song-role-lyricist = Người viết lời
song-role-writer = Tác giả
song-role-arranger = Người phối khí
song-role-producer = Nhà sản xuất
song-role-co-producer = Đồng sản xuất
song-role-mixing-engineer = Kỹ sư mix
song-role-mastering-engineer = Kỹ sư master
song-role-recording-engineer = Kỹ sư thu âm
song-role-engineer = Kỹ sư âm thanh
song-role-publisher = Nhà phát hành
song-role-assistant-engineer = Trợ lý kỹ sư
song-role-executive-producer = Giám đốc sản xuất
song-role-vocalist = Giọng hát
song-role-background-vocalist = Hát bè
song-role-programmer = Lập trình nhạc
song-role-soloist = Nghệ sĩ solo
song-role-choir = Dàn hợp xướng
song-role-chorus-master = Chỉ huy hợp xướng
song-role-concertmaster = Bè trưởng violin
song-tempo = Nhịp độ
song-language = Ngôn ngữ
song-explicit = Tục tĩu
song-local = Tệp cục bộ
artist-about = Giới thiệu nghệ sĩ
artist-about-fallback = Khám phá các bài hát và bản phát hành nổi bật của nghệ sĩ.
artist-about-open = Chuyển đến nghệ sĩ
song-copyright = © { $notice }
track-row-name = { $title } của { $artists }

# tags
tags-edit-title = Sửa thẻ
tags-sheet-song = Bài hát
tags-sheet-album = Album
tags-sheet-details = Chi tiết
tags-title = Tiêu đề
tags-artist = Nghệ sĩ
tags-artists = Các nghệ sĩ
tags-add-artist = Thêm nghệ sĩ
tags-remove-artist = Xóa nghệ sĩ này
tags-track = Số thứ tự bài hát
tags-track-total = Số bài hát trong bản phát hành
tags-disc = Số đĩa
tags-disc-total = Tổng số đĩa trong bản phát hành
tags-album = Album
tags-album-artist = Nghệ sĩ album
tags-album-artists = Các nghệ sĩ album
tags-year = Năm
tags-genre = Thể loại
tags-composer = Nhà soạn nhạc
tags-publisher = Nhà phát hành
tags-isrc = ISRC
tags-comment = Ghi chú
tags-keep-dates = Giữ ngày của tệp

# New releases
releases-eyebrow = Từ các nghệ sĩ bạn theo dõi
releases-checking = Đang kiểm tra { $done } / { $total } nghệ sĩ
releases-filters = Loại bản phát hành
releases-filter-albums = Album
releases-filter-singles = Đĩa đơn và EP
releases-filter-compilations = Tuyển tập
releases-filter-appears-on = Xuất hiện trong
releases-empty = Các nghệ sĩ bạn theo dõi không phát hành gì trong khoảng thời gian này.
releases-no-artists = Hãy theo dõi nghệ sĩ để xem bản phát hành mới của họ ở đây.
releases-filtered = Không có bản phát hành nào thuộc các loại này.
releases-not-loaded = Không tải được bản phát hành mới.
releases-load-more = Tải thêm
releases-this-week = Tuần này
releases-last-week = Tuần trước
releases-month = { $month ->
    [1] Tháng 1
    [2] Tháng 2
    [3] Tháng 3
    [4] Tháng 4
    [5] Tháng 5
    [6] Tháng 6
    [7] Tháng 7
    [8] Tháng 8
    [9] Tháng 9
    [10] Tháng 10
    [11] Tháng 11
   *[12] Tháng 12
}
releases-month-year = { releases-month }, { $year }
releases-unsupported = Dịch vụ này chưa hỗ trợ Bản phát hành mới.
releases-guest = Bản phát hành mới không dùng được trong chế độ khách. Khi chưa đăng nhập, Tafla không biết bạn theo dõi nghệ sĩ nào.
releases-offline = Hãy kết nối lại để tải nốt các bản phát hành mới.
releases-incomplete = Không tải được bản phát hành của một số nghệ sĩ.
statistics-title = Thống kê của bạn
statistics-periods = Khoảng thời gian
statistics-period-week = Tuần
statistics-period-month = Tháng
statistics-period-year = Năm
statistics-period-all = Toàn bộ
statistics-listened-week = Thời gian nghe tuần này
statistics-listened-month = Thời gian nghe tháng này
statistics-listened-year = Thời gian nghe năm nay
statistics-listened-all = Tổng thời gian nghe
statistics-hours = { $hours } giờ { $minutes } phút
statistics-minutes = { $minutes } phút
statistics-more = Nhiều hơn { $time } so với cùng thời điểm { $period ->
    [week] tuần trước
    [month] tháng trước
   *[year] năm ngoái
}
statistics-less = Ít hơn { $time } so với cùng thời điểm { $period ->
    [week] tuần trước
    [month] tháng trước
   *[year] năm ngoái
}
statistics-same = Bằng với cùng thời điểm { $period ->
    [week] tuần trước
    [month] tháng trước
   *[year] năm ngoái
}
statistics-plays = lượt phát
statistics-songs = bài hát khác nhau
statistics-peak = Lúc bạn nghe nhiều nhất
statistics-chart-days = Thời gian nghe theo ngày
statistics-chart-months = Thời gian nghe theo tháng
statistics-chart-hours = Thời gian nghe theo giờ trong ngày
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Nghệ sĩ được phát nhiều nhất
statistics-top-songs = Bài hát được phát nhiều nhất
statistics-top-albums = Album được phát nhiều nhất
statistics-empty = Chưa đủ dữ liệu để thống kê
statistics-empty-detail = Hãy nghe vài bài hát, rồi nghệ sĩ, bài hát và album bạn yêu thích sẽ xuất hiện ở đây.
statistics-not-loaded = Không tải được thống kê.
statistics-note = Thống kê tính những gì bạn phát trong Tafla, còn trên thiết bị khác thì chỉ khi Tafla đang mở.
statistics-note-since = { statistics-note } Tính từ { $date }.
statistics-estimated = Thời gian nghe đến { $date } được ước tính từ lịch sử nghe của bạn.
statistics-earlier = Trước đó
statistics-later = Sau đó
statistics-listened = Thời gian nghe
statistics-listened-range = Thời gian nghe: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when }, { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = Nhiều hơn { $time } so với { $period ->
    [week] tuần
    [month] tháng
   *[year] năm
} trước đó
statistics-less-before = Ít hơn { $time } so với { $period ->
    [week] tuần
    [month] tháng
   *[year] năm
} trước đó
statistics-same-before = Bằng với { $period ->
    [week] tuần
    [month] tháng
   *[year] năm
} trước đó
statistics-share = { $percent }% { $period ->
    [week] của cả tuần
    [month] của cả tháng
    [year] của cả năm
   *[all] tổng thời gian nghe
}
statistics-back = Quay lại toàn bộ khoảng thời gian
statistics-back-hours = Quay lại tất cả các giờ
statistics-day-ahead = Ngày này vẫn chưa tới
statistics-month-ahead = Tháng này vẫn chưa tới
statistics-quiet = Ở đây thật yên ắng
statistics-quiet-day = Hôm đó không phát gì cả.
statistics-quiet-then = Khi đó không phát gì cả.
statistics-quiet-hour = Không phát gì vào giờ này.
statistics-quiet-yet = Chưa phát gì cả. Hãy bật một bài và nó sẽ xuất hiện ở đây.
statistics-open-history = Mở lịch sử nghe của bạn
statistics-show-songs = Hiện toàn bộ bảng xếp hạng bài hát
statistics-open-day = Hiện ngày đó
statistics-order = Thứ tự
statistics-order-plays = Lượt phát
statistics-order-time = Thời gian
statistics-long-artists = Nghệ sĩ bạn nghe lâu nhất
statistics-long-songs = Bài hát bạn nghe lâu nhất
statistics-long-albums = Album bạn nghe lâu nhất
statistics-show-all = Hiện tất cả ({ $count })
statistics-play-top = Phát top { $count }
statistics-save = Lưu thành danh sách phát
statistics-days = { $count ->
   *[other] { $count } ngày
}
statistics-streak = liên tiếp có nhạc, kỷ lục của bạn là { $longest }
statistics-streak-record = liên tiếp có nhạc, đó là kỷ lục của bạn!
statistics-streak-longest = liên tiếp là chuỗi ngày có nhạc dài nhất của bạn
statistics-busiest = Ngày bạn nghe nhiều nhất: { $time }
statistics-newcomers = nghệ sĩ bạn nghe lần đầu
song-fans = Người hâm mộ
song-fans-boards = Bảng xếp hạng người hâm mộ
song-fans-top = Nhiều nhất
song-fans-first = Đầu tiên
song-fans-top-caption = Phát bài này nhiều nhất
song-fans-first-caption = Phát bài này nhiều nhất trong { $days ->
    [1] ngày đầu tiên
   *[other] { $days } ngày đầu tiên
}
song-fan-plays = { $count ->
   *[other] { $shown } lượt phát
}

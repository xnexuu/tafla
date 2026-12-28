members-title = 成員
members-empty = 發起或加入一起聽，即可看到誰在和你一起收聽
members-picked = 將正在播放的歌曲加入了播放佇列
members-listens-on = { $name }，正在用 { $service } 聆聽
participants-title = 參與者
participants-open = 顯示參與者
participants-two = { $first } 和 { $second }
participants-more = { $first }、{ $second } 和其他 { $others } 人
participants-you = { $name }（你）
participants-creator = 建立者
participants-contributor = 協作者
participants-viewer = 可以聆聽
participants-added = { $count ->
    [0] 未新增歌曲
   *[other] { $count } 首歌曲
}
participants-profile = 開啟個人資料
participants-incomplete = 尚未新增任何歌曲的人可能不會顯示在這裡。
participants-open-in = 在 { $service } 中開啟
playlist-invite = 複製邀請連結
playlist-leave = 退出播放清單

# login
login-restoring = 正在檢查已儲存的工作階段…
login-authorizing = 正在瀏覽器中等待授權…
login-browser-confirmed = 登入完成。你可以返回 Tafla 了。
login-signed-in = 已以 { $name } 的身分登入
login-failed-title = 登入失敗
login-window-title = 登入 { $provider }
challenge-window-title = 向 { $provider } 證明你不是機器人
login-problem-region = Spotify 不會從你所在的國家/地區開啟工作階段。請從你的居住國家/地區登入，或變更 Spotify 帳號上的國家/地區。
login-problem-credentials = 你為此服務儲存的工作階段已失效。請重新登入以繼續。
login-problem-password = 伺服器不接受該使用者名稱和密碼。請檢查後重試。
login-problem-server = Tafla 無法連線到該伺服器。請檢查位址和連接埠、伺服器是否正在執行；若是 https 位址，也請檢查其憑證是否受信任。
login-problem-network = Tafla 無法連線到音樂服務。請檢查網路連線並重試。
login-problem-blocked = 音樂服務拒絕來自你所在網路的連線。如果你在使用 VPN，請嘗試更換伺服器或將其關閉。
login-problem-cancelled = 登入未在瀏覽器中獲得批准，或已逾時。請重新開始以完成登入。
login-problem-refused = Spotify 拒絕了登入請求。請稍等片刻後重試。
login-problem-window = 無法開啟登入視窗。它需要 Microsoft Edge WebView2。請從 Microsoft 網站安裝或更新 WebView2，或選擇手動貼上 Cookies。
login-problem-premium = Tafla 透過 Spotify Premium 串流，而此帳號沒有 Premium。請使用 Premium 帳號登入以繼續。
login-problem-subscription = 此 Apple ID 沒有有效的訂閱。
login-subscription-check = 檢視 Apple Music
login-sign-in = 使用 { $provider } 登入
login-connect-cookies = 手動貼上 Cookies
login-cookie-open = 開啟 { $provider }
login-cookie-submit = 繼續
login-cookie-hint = 在此貼上 Cookie 請求標頭
login-cookie-step-1 = 開啟 music.youtube.com 並確保你已登入。使用無痕視窗效果最好。
login-cookie-step-2 = 按 F12，開啟網路（Network）分頁並重新整理頁面。
login-cookie-step-3 = 選擇任意名為「browse」或「next」的請求。
login-cookie-step-4 = 在標頭（Headers）中，找到請求標頭（Request Headers）下的 Cookie，按一下滑鼠右鍵並複製其值。
login-cookie-step-note = 請確保貼上完整值，包括 SAPISID 和 __Secure-3PAPISID。
login-cookie-header-title = 貼上你的 { $provider } Cookies 以完成登入
login-cookie-apple-step-3 = 選擇任意發往 { $site } 的請求。
login-cookie-apple-note = 請確保貼上完整值，包括 { $cookie }。
login-cookie-named-title = 貼上你的 { $provider } Cookie 以完成登入
login-cookie-named-hint = 在此貼上 Cookie 值
login-cookie-named-step-1 = 開啟 { $site } 並確保你已登入。
login-cookie-named-step-2 = 按 F12，在 Firefox 中開啟儲存空間（Storage）分頁，或在 Chrome 中開啟應用程式（Application）分頁。
login-cookie-named-step-3 = 展開 Cookies，選擇 { $site }，然後找到名為 { $cookie } 的 Cookie。
login-cookie-named-step-4 = 按兩下其值並複製。
login-cookie-named-note = 只需 { $cookie } 的值即可。從網路（Network）分頁複製的完整 Cookie 請求標頭也可以。
login-guest-title = 訪客模式
login-guest-use = 使用訪客模式
login-device-code = 在 { $url } 輸入此代碼
login-server-title = 連線到你的 Subsonic 伺服器
login-server-detail = Navidrome、Gonic 或任意 OpenSubsonic 伺服器。
login-subsonic-hint = 適用於 Navidrome、Gonic 及其他 OpenSubsonic 伺服器。
login-server-hint = https://music.example.com
login-jellyfin-title = 連線到 Jellyfin
login-jellyfin-detail = 使用你的 Jellyfin 帳號登入。
login-quick-connect = 使用快速連線登入
login-username-hint = 使用者名稱
login-password-hint = 密碼
login-server-submit = 登入
login-server-edit-title = 編輯伺服器
login-password-keep = 留空即可保留目前的密碼。
login-connection-name = 名稱
login-connection-name-hint = 家用伺服器
login-account-title = 選擇一個帳號
login-account-detail = 此工作階段登入了多個 Google 帳號。請選擇 Tafla 應使用的帳號。
login-profile-title = 選擇個人資料
login-profile-detail = 此帳號有多個個人資料。請選擇 Tafla 應使用的個人資料。
login-server-pick-title = 選擇伺服器
login-server-pick-detail = 此 Plex 帳號可以使用多台伺服器。請選擇要讓 Tafla 播放音樂的伺服器。
login-library-title = 選擇音樂資料庫
login-library-detail = 此伺服器有多個音樂資料庫。請選擇 Tafla 應顯示的音樂資料庫。
login-choose-title = 登入 { $provider }
login-choose-detail = 選擇登入 { $provider } 的方式。
login-providers = 音樂服務
login-welcome-title = 歡迎使用 Tafla
login-welcome-detail = 你之後可以在設定中新增更多服務。
login-headline = 你的音樂，全在這裡
login-spotify-detail = 連結你的 Spotify Premium 帳號。登入會在瀏覽器中的 Spotify 官方頁面進行。
login-connect-spotify = 連結 Spotify
login-other-services = 其他服務
login-or = 或
login-offline-title = 離線
login-offline-use = 離線繼續
folder-empty = 這個資料夾是空的
folder-missing = 這個資料夾已不在你的音樂資料庫中

# album and playlist pages

# artist page
artist-eyebrow = 藝人
artist-monthly-listeners = { $count ->
   *[other] { $value } 位每月聽眾
}
artist-followers = { $count ->
   *[other] { $value } 位追蹤者
}
artist-popular = 熱門
artist-popular-empty = 這位藝人暫無可播放內容
artist-favorite-songs = 你收藏的歌曲
artist-favorite-songs-count = { $count ->
   *[other] 收藏中有 { $count } 首歌曲
}
artist-releases = 發行作品
artist-filter-all = 全部
artist-filter-singles = 單曲
artist-filter-eps = EP
artist-playlists = 播放清單
artist-appears-on = 收錄於
album-also-like = 你可能也喜歡
album-label = ℗ { $label }

# user profile page
user-eyebrow = 個人資料
user-followers = { $count ->
   *[other] { $value } 位追蹤者
}
user-following = { $count ->
   *[other] 正在追蹤 { $value } 人
}
user-follow = 追蹤
user-followed = 追蹤中
user-unfollow = 取消追蹤
user-playlists = 公開播放清單
user-playlists-empty = 還沒有公開播放清單
home-greeting-morning = 早安
home-greeting-afternoon = 午安
home-greeting-evening = 晚安

# home page
home-quick-picks = 快速推薦
home-quick-picks-empty = 收藏幾首歌後，它們會顯示在這裡
home-recently-added = 最近新增
home-newest-releases = 最新發行
home-recently-played = 最近播放
home-suggested = 等你發現的歌曲
home-most-played = 最常播放
home-favorite-albums = 收藏的專輯
home-artists = 藝人
home-collection-albums = 你音樂資料庫中的專輯

# powerbar (quick search)
powerbar-title = 快速搜尋
powerbar-open = 開啟
powerbar-song = 前往歌曲
powerbar-mine = 你的音樂資料庫
powerbar-others = 來自 { $name }

# search page
search-placeholder = 你想聽什麼？
search-browse = 瀏覽
search-submit = 搜尋
search-open-link = 在 Tafla 中開啟連結
search-recent = 最近搜尋
search-forget = 從歷史紀錄中移除
genre-empty = 這裡暫時沒有可顯示的內容
genre-featured = 精選
search-best-match = 最相符的結果
search-no-matches = 沒有相符的結果
search-results = 結果
search-artists = 藝人
search-albums-playlists = 專輯和播放清單
search-tag = { $kind } ·
search-saved =
    { $count ->
       *[other] 音樂資料庫中有 { $count } 首歌曲
    }

# song page
song-eyebrow = 歌曲
song-view-album = 檢視專輯
song-on-album = 收錄於「{ $album }」
song-similar = 更多相似歌曲
song-waveform = 波形
song-yours = 你的紀錄
song-yours-plays = { $count ->
   *[other] 播放過 { $count } 次
}
song-yours-liked = 收藏日期：{ $date }
song-yours-playlists = { $count ->
   *[other] 在你的播放清單中
}
song-show-in-folder = 在資料夾中顯示
song-album-artist = 專輯藝人
song-streams-count = { $count ->
   *[other] { $shown } 次串流
}
song-description = 說明
song-position = 位置
song-label = 唱片公司
song-credits = 製作人員
song-performed-by = 表演者
song-credits-performance = 演出者
song-credits-writing = 作曲與作詞
song-credits-production = 製作與工程
song-credits-sources = 來源
song-role-main-artist = 主要藝人
song-role-featured-artist = 客座藝人
song-role-performer = 演出者
song-role-remixer = 混音重製
song-role-actor = 演員
song-role-conductor = 指揮
song-role-orchestra = 管弦樂團
song-role-composer = 作曲
song-role-lyricist = 作詞
song-role-writer = 詞曲創作
song-role-arranger = 編曲
song-role-producer = 製作人
song-role-co-producer = 共同製作人
song-role-mixing-engineer = 混音工程師
song-role-mastering-engineer = 母帶後製工程師
song-role-recording-engineer = 錄音工程師
song-role-engineer = 工程師
song-role-publisher = 發行商
song-role-assistant-engineer = 助理工程師
song-role-executive-producer = 執行製作人
song-role-vocalist = 人聲
song-role-background-vocalist = 和聲
song-role-programmer = 程式編寫
song-role-soloist = 獨奏／獨唱
song-role-choir = 合唱團
song-role-chorus-master = 合唱指導
song-role-concertmaster = 樂團首席
song-tempo = 速度
song-language = 語言
song-explicit = 露骨內容
song-local = 本機檔案
artist-about = 關於藝人
artist-about-fallback = 探索這位藝人的熱門歌曲和發行作品。
artist-about-open = 前往藝人
song-copyright = © { $notice }
track-row-name = { $title }，{ $artists }

# tags
tags-edit-title = 編輯標籤
tags-sheet-song = 歌曲
tags-sheet-album = 專輯
tags-sheet-details = 詳情
tags-title = 標題
tags-artist = 藝人
tags-artists = 藝人
tags-add-artist = 新增藝人
tags-remove-artist = 移除此藝人
tags-track = 歌曲編號
tags-track-total = 發行歌曲總數
tags-disc = 碟片編號
tags-disc-total = 發行碟片總數
tags-album = 專輯
tags-album-artist = 專輯藝人
tags-year = 年份
tags-genre = 曲風
tags-composer = 作曲家
tags-publisher = 發行商
tags-isrc = ISRC
tags-comment = 備註
tags-keep-dates = 保留檔案日期
# New releases and radio
release-countdown-heading = 發行倒數
release-countdown-left = 距離發行還有 { $days } 天 { $hours } 小時 { $minutes } 分 { $seconds } 秒
release-countdown-days = { $count ->
   *[other] 天
}
release-countdown-hours = { $count ->
   *[other] 小時
}
release-countdown-minutes = { $count ->
   *[other] 分
}
release-countdown-seconds = { $count ->
   *[other] 秒
}
album-more-by = 更多 { $artist } 的作品
album-similar-artists = 相似藝人
album-disc = 第 { $number } 張光碟
album-disc-work = 第 { $number } 張 · { $work }
album-other-tracks = 其他曲目
powerbar-queue = 新增到播放佇列
search-songs-stations = 歌曲與電台
search-services = 結果中的服務
search-also-on = { $name } 上也有
search-plays-from = 從 { $name } 播放
search-services-all = 全部
search-service-count = { $name } · { $count }
search-service-asking = 正在搜尋 { $name }…
search-service-waiting = 仍在搜尋…
search-service-found = { $name }：{ $count ->
    [0] 找不到任何內容
   *[other] { $count } 筆結果
}
search-service-lost = 目前無法連線到 { $name }。按一下重試
search-service-checked = { $name } 想確認你是真人。按一下進行驗證
tags-album-artists = 專輯藝人
releases-eyebrow = 來自你追蹤的藝人
releases-checking = 正在檢查藝人…{ $done } / { $total }
releases-filters = 發行類型
releases-filter-albums = 專輯
releases-filter-singles = 單曲與 EP
releases-filter-compilations = 合輯
releases-filter-appears-on = 參與作品
releases-empty = 你追蹤的藝人在這段期間沒有發行作品。
releases-no-artists = 追蹤藝人，即可在此查看他們的最新作品。
releases-filtered = 沒有符合這些類型的作品。
releases-not-loaded = 無法載入最新發行作品。
releases-load-more = 載入更多
releases-this-week = 本週
releases-last-week = 上週
releases-month = { $month ->
    [1] 1 月
    [2] 2 月
    [3] 3 月
    [4] 4 月
    [5] 5 月
    [6] 6 月
    [7] 7 月
    [8] 8 月
    [9] 9 月
    [10] 10 月
    [11] 11 月
   *[12] 12 月
}
releases-month-year = { $year } 年 { releases-month }
releases-unsupported = 此服務尚未支援最新發行功能。
releases-guest = 訪客模式無法使用最新發行功能。請先登入，Tafla 才能得知你追蹤了哪些藝人。
releases-offline = 請重新連線以完成載入最新發行作品。
releases-incomplete = 無法載入部分藝人的作品。
statistics-title = 你的統計
statistics-periods = 期間
statistics-period-week = 週
statistics-period-month = 月
statistics-period-year = 年
statistics-period-all = 所有時間
statistics-listened-week = 本週聆聽時間
statistics-listened-month = 本月聆聽時間
statistics-listened-year = 今年聆聽時間
statistics-listened-all = 總聆聽時間
statistics-hours = { $hours } 小時 { $minutes } 分
statistics-minutes = { $minutes } 分鐘
statistics-more = { $period ->
    [week] 比上週同期多 { $time }
    [month] 比上個月同期多 { $time }
   *[year] 比去年同期多 { $time }
}
statistics-less = { $period ->
    [week] 比上週同期少 { $time }
    [month] 比上個月同期少 { $time }
   *[year] 比去年同期少 { $time }
}
statistics-same = { $period ->
    [week] 與上週同期相同
    [month] 與上個月同期相同
   *[year] 與去年同期相同
}
statistics-plays = { $count ->
   *[other] 次播放
}
statistics-songs = { $count ->
   *[other] 首不同的歌曲
}
statistics-peak = 你最常聆聽的時段
statistics-chart-days = 每日聆聽時間
statistics-chart-months = 每月聆聽時間
statistics-chart-hours = 一天中各時段的聆聽時間
statistics-bar = { $when }：{ $time }，{ $plays }
statistics-top-artists = 最常播放的藝人
statistics-top-songs = 最常播放的歌曲
statistics-top-albums = 最常播放的專輯
statistics-empty = 資料還太少，無法統計
statistics-empty-detail = 聽幾首歌後，你最愛的藝人、歌曲和專輯就會顯示在這裡。
statistics-not-loaded = 無法載入統計。
statistics-note = 統計範圍包括你在 Tafla 中播放的內容；在其他裝置上播放的內容，僅在 Tafla 開啟時計入。
statistics-note-since = { statistics-note }從 { $date } 開始統計。
statistics-estimated = 截至 { $date } 的聆聽時間是根據你的播放紀錄估算的。
statistics-earlier = 較早
statistics-later = 較晚
statistics-listened = 聆聽時間
statistics-listened-range = 聆聽時間：{ $range }
statistics-day = { $month }{ $day }日（{ $weekday }）
statistics-with-year = { $year }年{ $when }
statistics-range-month = { $month }{ $from }–{ $to }日
statistics-range-months = { $first }{ $from }日 – { $last }{ $to }日
statistics-range-full = { $from } – { $to }
statistics-more-before = 比前一{ $period ->
    [week] 週
    [month] 個月
   *[year] 年
}多 { $time }
statistics-less-before = 比前一{ $period ->
    [week] 週
    [month] 個月
   *[year] 年
}少 { $time }
statistics-same-before = 與前一{ $period ->
    [week] 週
    [month] 個月
   *[year] 年
}相同
statistics-share = { $period ->
    [week] 佔整週的 { $percent }%
    [month] 佔整個月的 { $percent }%
    [year] 佔全年的 { $percent }%
   *[all] 佔你所有聆聽內容的 { $percent }%
}
statistics-back = 返回整個期間
statistics-back-hours = 返回所有時段
statistics-day-ahead = 這一天還沒到
statistics-month-ahead = 這個月還沒到
statistics-quiet = 這裡一片安靜
statistics-quiet-day = 那天沒有播放任何內容。
statistics-quiet-then = 那段期間沒有播放任何內容。
statistics-quiet-hour = 這個時段沒有播放任何內容。
statistics-quiet-yet = 還沒有播放任何內容。放點音樂，就會顯示在這裡。
statistics-open-history = 開啟你的聆聽紀錄
statistics-show-songs = 顯示完整的歌曲排行
statistics-open-day = 顯示那一天
statistics-order = 排序
statistics-order-plays = 播放次數
statistics-order-time = 時間
statistics-long-artists = 聆聽時間最長的藝人
statistics-long-songs = 聆聽時間最長的歌曲
statistics-long-albums = 聆聽時間最長的專輯
statistics-show-all = 顯示全部（{ $count }）
statistics-play-top = 播放前 { $count } 首
statistics-save = 另存為播放清單
statistics-days = { $count ->
   *[other] { $count } 天
}
statistics-streak = 連續有音樂相伴，最長紀錄是 { $longest }
statistics-streak-record = 連續有音樂相伴，這是你的最長紀錄！
statistics-streak-longest = 是你連續聽音樂的最長紀錄
statistics-busiest = 你聽得最多的一天：{ $time }
statistics-newcomers = { $count ->
   *[other] 位你首次聽到的藝人
}
song-fans = 粉絲
song-fans-boards = 粉絲排行榜
song-fans-top = 最常聽
song-fans-first = 初期最常聽
song-fans-top-caption = 播放次數最多
song-fans-first-caption = 發行後前 { $days } 天內播放次數最多
song-fan-plays = { $count ->
   *[other] { $shown } 次播放
}

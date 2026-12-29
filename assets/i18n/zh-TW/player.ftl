# queue panel
queue-title = 播放佇列
queue-history = 歷史紀錄
queue-now-playing = 正在播放
playing-open-lyrics = 開啟歌詞
lyrics-centre = 歌詞置中
lyrics-centre-leave = 返回封面
friends-title = 好友動態
friends-now = 現在
friends-row = { $name }：{ $title }，{ $artists }
friends-own-row = 你（{ $name }）：{ $title }，{ $artists }
friends-you = 你
friends-loading = 正在查詢好友播放的內容…
friends-empty = 目前沒有好友動態
friends-empty-detail = 你追蹤的人分享播放內容後，就會顯示在這裡。
friends-failed = 無法載入好友動態
friends-failed-detail = 你的音樂服務並未正式提供此功能，因此可能有時無法使用。
queue-from = 來自
queue-from-radio = { $name } 電台
queue-next-in-queue = 播放佇列中的下一首
queue-up-next = 接下來播放
queue-reset = 重設
queue-clear = 清空
queue-save = 另存為播放清單
player-add-to-playlist = 新增到播放清單
queue-added-by = 由 { $name } 新增
queue-empty = 播放佇列為空
queue-similar = 相似歌曲
queue-radio = 自動播放相似歌曲
queue-recommended = 由智慧隨機播放推薦
queue-return-playing = 返回正在播放
queue-peek-next = 下一首
queue-peek-open = 開啟播放佇列

# player bar
player-nothing-playing = 未播放
player-shuffle = 隨機播放
player-shuffle-on = 隨機播放已開啟
player-shuffle-smart = 智慧隨機播放
player-repeat = 循環
player-repeat-all = 全部循環
player-repeat-one = 單曲循環
player-mute = 靜音
player-unmute = 取消靜音
player-previous = 上一首
player-next = 下一首
player-fullscreen = 正在播放
player-fullscreen-leave = 退出正在播放
player-time-left = -{ $time }
player-time-left-spoken = 剩餘 { $time }
devices-this-computer = 此電腦
devices-connecting = 正在連線…
player-away = 正在 { $device } 上播放
player-away-connecting = 正在連線到 { $device }
player-away-here = 在這裡播放
devices-jam-join = 加入 Jam…
devices-jam-join-title = 加入 Jam
devices-jam-join-detail = 貼上好友分享給你的連結
devices-jam-link-hint = Jam 連結
devices-jam-start = 發起 Jam
devices-jam-copy = 複製 Jam 連結
devices-jam-code-menu = 顯示 QR 碼
devices-jam-code-title = 掃描 QR 碼加入 { $host } 的 Jam
devices-jam-code-title-anonymous = 掃描 QR 碼加入 Jam
devices-jam-code-close = 關閉
devices-jam-leave = 退出 Jam
devices-jam-end = 結束 Jam
devices-jam-host = 主持人
devices-jam-you = 你
devices-jam-remove = 移除
devices-jam-people = { $count ->
   *[other] 此 Jam 中有 { $count } 人
    }
devices-jam-remove-member = 移除 { $name }
devices-jam-invite-title = 加入 { $host } 的 Jam？
devices-jam-invite-title-anonymous = 加入此 Jam？
devices-jam-invite-detail = { $count ->
   *[other] 已有 { $count } 人在此 Jam 中。
}
devices-jam-invite-join = 加入
player-sessions = 一起聽
devices-spotify-jams = Spotify Jam
devices-session-start = 發起一起聽
devices-session-join = 加入一起聽…
devices-session-join-title = 加入一起聽
devices-session-join-detail = 輸入好友分享給你的代碼
devices-session-join-confirm = 加入
player-session-looking = 正在你的服務中尋找 { $name }
player-session-held = 等待一起聽換到 { $name } 之後的歌曲
devices-session-code = 一起聽代碼
devices-session-code-menu = 顯示一起聽代碼
devices-session-code-title = 你的一起聽代碼
devices-session-code-detail = 任何登入了 { $provider } 的人都可以用此代碼加入
devices-session-code-detail-any = 任何人都可以用此代碼加入，不論使用哪個串流服務
devices-session-code-close = 完成
devices-session-copy = 複製代碼
devices-session-leave = 退出一起聽
devices-session-end = 結束一起聽
devices-session-reconnecting = 正在重新連線…
devices-session-people = { $count ->
   *[other] { $count } 人正在一起聽
    }
fullscreen-artwork = 封面
fullscreen-lyrics-beside = 封面與歌詞
fullscreen-panels = 正在播放檢視

# play button
play-pause = 暫停
play-resume = 繼續播放
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = 其他編解碼器
comments-title = 留言
comments-nothing = 播放歌曲即可閱讀聽眾的留言
comments-unsupported = 這首歌的服務不提供留言
comments-failed = 無法載入留言
comments-empty = 還沒有人留言
comments-closed = 這首歌已關閉留言
comments-loading = 正在載入更多留言…
comments-row = { $name }：{ $text }
comments-row-at = { $name }（{ $time }）：{ $text }
comments-play-from = 從 { $time } 開始播放
comments-reply = 回覆
comments-delete = 刪除
comments-artist = 藝人
comments-liked-by = { $name } 喜歡
comments-replies = { $count ->
   *[other] { $count } 則回覆
}
comments-replies-hide = 隱藏回覆
comments-replies-more = 更多回覆
comments-read-more = 顯示更多
comments-loading-replies = 正在載入回覆…
comments-like = 喜歡
comments-unlike = 取消喜歡
comments-likes = { $count ->
   *[other] { $count } 個喜歡
}
comments-count = { $count ->
   *[other] { $count } 則留言
}
comments-reposts = { $count ->
   *[other] { $count } 次轉發
}
comments-repost = 轉發
comments-unrepost = 取消轉發
comments-count-thousands = { $value }K
comments-count-millions = { $value }M
comments-write-hint = 寫下留言
comments-reply-hint = 寫下回覆
comments-replying = 正在回覆 { $name }
comments-reply-cancel = 取消回覆
comments-send = 送出
comments-post-failed = 無法發布留言
comments-age-minutes = { $count ->
   *[other] { $count } 分鐘前
}
comments-age-hours = { $count ->
   *[other] { $count } 小時前
}
comments-age-days = { $count ->
   *[other] { $count } 天前
}
comments-age-weeks = { $count ->
   *[other] { $count } 週前
}
comments-age-months = { $count ->
   *[other] { $count } 個月前
}
comments-age-years = { $count ->
   *[other] { $count } 年前
}

# lyrics
lyrics-title = 歌詞
lyrics-idle = 播放一些內容以檢視歌詞
lyrics-loading = 正在查詢歌詞…
lyrics-missing = 抱歉，未找到歌詞！
lyrics-instrumental = 這首歌是純音樂
lyrics-failed = 無法連線到歌詞服務
lyrics-follow = 重新跟隨歌曲
lyrics-copy = 複製歌詞
lyrics-source = 歌詞來自 { $source }
lyrics-source-local = 歌詞來自本機檔案
lyrics-writers = 由 { $writers } 創作
lyrics-submitter = 由 { $name } 提供
lyrics-instrumental-break = 間奏
lyrics-translate = 翻譯歌詞
lyrics-pack-fetching = 正在下載{ $language }…
lyrics-pack-fetching-size = 正在下載{ $language }，{ $size } MB…
lyrics-pack-failed = 無法下載{ $language }
lyrics-pack-no-room = 磁碟空間不足，無法下載{ $language }
lyrics-pack-stop = 停止下載
lyrics-translating = 正在翻譯…
lyrics-translating-stop = 停止並在這台電腦上翻譯
lyrics-translate-again = 重新翻譯
lyrics-large-wrong-key = OpenRouter 不接受這組金鑰，因此由這台電腦翻譯
lyrics-large-no-credits = OpenRouter 餘額已用完，因此由這台電腦翻譯
lyrics-large-limit = 已達到 OpenRouter 的上限，因此暫時由這台電腦翻譯
lyrics-large-busy = 模型忙碌中，因此由這台電腦翻譯
lyrics-large-slow = 模型回應太慢，因此由這台電腦翻譯
lyrics-large-offline = 無法連線到 OpenRouter，因此由這台電腦翻譯
lyrics-large-refused = 模型拒絕了這首歌詞，因此由這台電腦翻譯
lyrics-large-privacy = OpenRouter 的隱私設定不允許使用此模型，因此由這台電腦翻譯
lyrics-large-muddled = 模型的回答沒有意義，因此由這台電腦翻譯
lyrics-large-gone = 所選模型已不存在，因此由這台電腦翻譯。請在設定中選擇其他模型。
likers-one = { $first } 喜歡
likers-two = { $first } 和 { $second } 喜歡
likers-more = { $first }、{ $second } 和你追蹤的其他 { $others } 人喜歡
mini-player-title = Tafla 迷你播放器
mini-player-new = 開啟迷你播放器
mini-player-main = 顯示主視窗

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }
player-apple-title = Apple Music 遙控
player-apple-waiting = 正在等待播放。請在 Apple Music 中按播放。
player-apple-connected = 已連線
player-apple-unavailable = Windows 沒有回應。正在重試…
player-apple-disconnect = 隱藏 Apple Music 遙控
phone-connected = 已連線
phone-connecting = 正在連線…
phone-lost = 連線已中斷
phone-retry = 重試
phone-unpaired = 這支手機尚未配對
phone-unpaired-detail = 請掃描電腦上 Tafla 設定中的 QR 碼。
phone-nothing = 未播放
phone-play = 播放
phone-pause = 暫停
phone-next = 下一首
phone-previous = 上一首
phone-volume = 音量
phone-position = 播放位置
phone-queue = 播放佇列
phone-queue-empty = 播放佇列為空
phone-queue-more = 還有 { $count } 首
phone-busy = 已連線的手機過多
phone-outdated = 請重新載入此頁面
phone-live = 直播
phone-now-playing = 正在播放
phone-library = 音樂資料庫
phone-back = 返回
phone-play-all = 播放
phone-shuffle = 隨機播放
phone-loading = 正在載入…
phone-failed = 無法載入此內容
phone-library-empty = 還沒有播放清單
phone-list-empty = 這裡沒有歌曲
phone-remote-title = 用手機控制
phone-remote-about = 透過你自己的網路，在手機瀏覽器中開啟一個頁面，讓你查看正在播放的內容並選擇歌曲。由於連線未加密，使用公用 Wi-Fi 時請保持關閉。
phone-remote-turn-on = 開啟
phone-remote-settings = 遙控設定
# radio playback
player-previous-station = 上一個電台
player-next-station = 下一個電台
play-stop = 停止

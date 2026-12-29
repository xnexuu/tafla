# queue panel
queue-title = 播放队列
queue-history = 历史记录
queue-now-playing = 正在播放
playing-open-lyrics = 打开歌词
lyrics-centre = 在中央显示歌词
lyrics-centre-leave = 返回封面
friends-title = 好友动态
friends-now = 现在
friends-row = { $name }：{ $title }，{ $artists }
friends-own-row = 你（{ $name }）：{ $title }，{ $artists }
friends-you = 你
friends-loading = 正在查看好友在听什么…
friends-empty = 目前没有好友在听歌
friends-empty-detail = 你关注的人分享收听动态后，会显示在这里。
friends-failed = 无法加载好友动态
friends-failed-detail = 你的音乐服务仅以非官方方式提供此功能，因此可能不是每次都有效。
queue-from = 来自
queue-from-radio = { $name } 电台
queue-next-in-queue = 播放队列中的下一首
queue-up-next = 接下来播放
queue-reset = 重置
queue-clear = 清空
queue-save = 保存为播放列表
player-add-to-playlist = 添加到播放列表
queue-added-by = 由 { $name } 添加
queue-empty = 播放队列为空
queue-similar = 相似歌曲
queue-radio = 自动播放相似歌曲
queue-recommended = 由智能随机播放推荐
queue-return-playing = 返回正在播放
queue-peek-next = 下一首
queue-peek-open = 打开播放队列

# player bar
player-nothing-playing = 未播放
player-shuffle = 随机播放
player-shuffle-on = 随机播放已开启
player-shuffle-smart = 智能随机播放
player-repeat = 循环
player-repeat-all = 全部循环
player-repeat-one = 单曲循环
player-mute = 静音
player-unmute = 取消静音
player-previous = 上一首
player-next = 下一首
player-previous-station = 上一个电台
player-next-station = 下一个电台
player-fullscreen = 正在播放
player-fullscreen-leave = 退出正在播放
player-time-left = -{ $time }
player-time-left-spoken = 剩余 { $time }
devices-this-computer = 此电脑
devices-connecting = 正在连接…
player-away = 正在 { $device } 上播放
player-away-connecting = 正在连接到 { $device }
player-away-here = 在此播放
devices-jam-join = 加入 Jam…
devices-jam-join-title = 加入 Jam
devices-jam-join-detail = 粘贴好友分享给你的链接
devices-jam-link-hint = Jam 链接
devices-jam-start = 发起 Jam
devices-jam-copy = 复制 Jam 链接
devices-jam-code-menu = 显示二维码
devices-jam-code-title = 扫码加入 { $host } 的 Jam
devices-jam-code-title-anonymous = 扫码加入 Jam
devices-jam-code-close = 关闭
devices-jam-leave = 退出 Jam
devices-jam-end = 结束 Jam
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
player-sessions = 一起听
devices-spotify-jams = Spotify Jam
devices-session-start = 发起一起听
devices-session-join = 加入一起听…
devices-session-join-title = 加入一起听
devices-session-join-detail = 输入好友分享给你的代码
devices-session-join-confirm = 加入
player-session-looking = 正在你的服务中查找 { $name }
player-session-held = 正在等待其他人听完 { $name }
devices-session-code = 一起听代码
devices-session-code-menu = 显示一起听代码
devices-session-code-title = 你的一起听代码
devices-session-code-detail = 任何登录了 { $provider } 的人都可以用此代码加入
devices-session-code-detail-any = 任何人都可以用此代码加入，无论使用哪个服务收听
devices-session-code-close = 完成
devices-session-copy = 复制代码
devices-session-leave = 退出一起听
devices-session-end = 结束一起听
devices-session-reconnecting = 正在重新连接…
devices-session-people = { $count ->
   *[other] { $count } 人正在一起听
    }
fullscreen-artwork = 封面
fullscreen-lyrics-beside = 封面和歌词
fullscreen-panels = 正在播放视图

# play button
play-pause = 暂停
play-stop = 停止
play-resume = 继续播放
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = 其他编解码器

# comments
comments-title = 评论
comments-nothing = 播放一首歌曲，看看听众怎么说
comments-unsupported = 这首歌曲所在的服务没有评论功能
comments-failed = 无法加载评论
comments-empty = 还没有人评论这首歌曲
comments-closed = 这首歌曲已关闭评论
comments-loading = 正在加载更多评论…
comments-row = { $name }：{ $text }
comments-row-at = { $name }，{ $time }：{ $text }
comments-play-from = 从 { $time } 开始播放
comments-reply = 回复
comments-delete = 删除
comments-artist = 歌手
comments-liked-by = { $name } 赞过
comments-replies = { $count ->
   *[other] { $count } 条回复
}
comments-replies-hide = 收起回复
comments-replies-more = 更多回复
comments-read-more = 展开全文
comments-loading-replies = 正在加载回复…
comments-like = 点赞
comments-unlike = 取消点赞
comments-likes = { $count ->
   *[other] { $count } 个赞
}
comments-count = { $count ->
   *[other] { $count } 条评论
}
comments-reposts = { $count ->
   *[other] { $count } 次转发
}
comments-repost = 转发
comments-unrepost = 取消转发
comments-count-thousands = { $value }K
comments-count-millions = { $value }M
comments-write-hint = 写评论
comments-reply-hint = 写回复
comments-replying = 正在回复 { $name }
comments-reply-cancel = 取消回复
comments-send = 发送
comments-post-failed = 无法发布评论
comments-age-minutes = { $count ->
   *[other] { $count } 分钟前
}
comments-age-hours = { $count ->
   *[other] { $count } 小时前
}
comments-age-days = { $count ->
   *[other] { $count } 天前
}
comments-age-weeks = { $count ->
   *[other] { $count } 周前
}
comments-age-months = { $count ->
   *[other] { $count } 个月前
}
comments-age-years = { $count ->
   *[other] { $count } 年前
}

# lyrics
lyrics-title = 歌词
lyrics-idle = 播放一些内容以查看歌词
lyrics-loading = 正在查找歌词…
lyrics-missing = 抱歉，未找到歌词！
lyrics-instrumental = 这首歌是纯音乐
lyrics-failed = 无法连接到歌词服务
lyrics-follow = 重新跟随歌曲
lyrics-copy = 复制歌词
lyrics-source = 歌词来自 { $source }
lyrics-source-local = 歌词来自本地文件
lyrics-writers = 由 { $writers } 创作
lyrics-submitter = 由 { $name } 提交
lyrics-instrumental-break = 间奏
lyrics-translate = 翻译歌词
lyrics-pack-fetching = 正在下载{ $language }…
lyrics-pack-fetching-size = 正在下载{ $language }，{ $size } MB…
lyrics-pack-failed = 无法下载{ $language }
lyrics-pack-no-room = 磁盘空间不足，无法下载{ $language }
lyrics-pack-stop = 停止下载
lyrics-translating = 正在翻译…
lyrics-translating-stop = 停止并在这台电脑上翻译
lyrics-translate-again = 重新翻译
lyrics-large-wrong-key = OpenRouter 不接受该密钥，因此由这台电脑翻译
lyrics-large-no-credits = OpenRouter 余额已用完，因此由这台电脑翻译
lyrics-large-limit = 已达到 OpenRouter 的限额，因此暂时由这台电脑翻译
lyrics-large-busy = 模型繁忙，因此由这台电脑翻译
lyrics-large-slow = 模型响应太慢，因此由这台电脑翻译
lyrics-large-offline = 无法连接 OpenRouter，因此由这台电脑翻译
lyrics-large-refused = 模型拒绝了这首歌词，因此由这台电脑翻译
lyrics-large-privacy = OpenRouter 的隐私设置不允许使用此模型，因此由这台电脑翻译
lyrics-large-muddled = 模型的回答没有意义，因此由这台电脑翻译
lyrics-large-gone = 所选模型已不存在，因此由这台电脑翻译。请在设置中选择其他模型。
likers-one = { $first } 赞过
likers-two = { $first } 和 { $second } 赞过
likers-more = { $first }、{ $second } 和你关注的另外 { $others } 人赞过
mini-player-title = Tafla 迷你播放器
mini-player-new = 打开迷你播放器
mini-player-main = 显示主窗口

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }
player-apple-title = Apple Music 遥控
player-apple-waiting = 正在等待播放。请在 Apple Music 中按播放键。
player-apple-connected = 已连接
player-apple-unavailable = Windows 没有响应。正在重试…
player-apple-disconnect = 隐藏 Apple Music 遥控
phone-connected = 已连接
phone-connecting = 正在连接…
phone-lost = 连接已断开
phone-retry = 重试
phone-unpaired = 此手机未配对
phone-unpaired-detail = 请扫描电脑上 Tafla 设置中的二维码。
phone-nothing = 未播放
phone-play = 播放
phone-pause = 暂停
phone-next = 下一首
phone-previous = 上一首
phone-volume = 音量
phone-position = 播放进度
phone-queue = 播放队列
phone-queue-empty = 播放队列为空
phone-queue-more = 还有 { $count } 首
phone-busy = 连接的手机过多
phone-outdated = 请刷新此页面
phone-live = 直播
phone-now-playing = 正在播放
phone-library = 音乐库
phone-back = 返回
phone-play-all = 播放
phone-shuffle = 随机播放
phone-loading = 加载中…
phone-failed = 无法加载此内容
phone-library-empty = 还没有播放列表
phone-list-empty = 这里没有歌曲
phone-remote-title = 用手机控制
phone-remote-about = 通过你自己的网络，在手机浏览器中打开一个页面，查看正在播放的内容并选歌。连接未加密，在公共 Wi-Fi 上请保持关闭。
phone-remote-turn-on = 开启
phone-remote-settings = 遥控设置

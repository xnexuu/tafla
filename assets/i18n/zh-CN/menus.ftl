# track menu
menu-new-playlist = 新建播放列表
menu-remove-copies-from-playlist = { $count ->
    [1] 从播放列表中移除 1 份副本
   *[other] 从播放列表中移除全部 { $count } 份副本
}
menu-new-folder = 新建文件夹
menu-import-playlist = 导入播放列表…
menu-playlist-from-folder = 从文件夹创建播放列表…
menu-no-playlists = 没有播放列表
menu-search-playlists = 搜索播放列表
menu-search-folders = 搜索文件夹
menu-save-library = 音乐库
menu-add-to-library = 添加到收藏
menu-remove-from-library = 从收藏中移除
menu-side-like = 添加到 { $name } 的收藏
menu-side-unlike = 从 { $name } 的收藏中移除
menu-remove-tracks-from-playlist = { $count ->
   *[other] 从播放列表中移除 { $count } 首歌曲
}
menu-remove-tracks-from-history = { $count ->
   *[other] 从历史记录中移除 { $count } 首歌曲
}
menu-download = 下载
menu-remove-download = 移除下载
menu-downloading = 正在下载。点击停止
menu-start-radio = 开启电台
menu-repost = 转发
menu-unrepost = 取消转发
menu-follow-person = 关注此人
menu-unfollow-person = 取消关注此人
menu-follow-checking = 正在检查是否已关注…
menu-go-to-album = 前往专辑
menu-go-to-artist = 前往歌手
menu-go-to-playlist = 前往播放列表
menu-go-to-folder = 前往文件夹
menu-move-to-folder = 移至文件夹
menu-folder-top = 不放入文件夹
menu-view-details = 查看详情
menu-open-in-apple-music = 在 Apple Music 中打开
menu-copy-link = 复制链接
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = 通过 sono.rs 可在任意服务中打开
menu-copy-local-path = 本地路径
menu-select-all = 全选
menu-remove-from-queue = 从播放队列中移除
menu-export-playlist = 导出播放列表…
menu-add-playlist-to-library = 添加到音乐库
menu-remove-playlist-from-library = 从音乐库中移除
menu-make-playlist-public = 设为公开
menu-make-playlist-private = 设为私密
menu-play-artist = 播放歌手
menu-play-album = 播放专辑
menu-play-playlist = 播放此播放列表
menu-play-from = 播放来源
menu-find-copy = 在其他服务中查找
menu-play-station = 播放电台

# playlist editor
menu-copy-link-none = 此项没有可分享的链接
menu-copy-link-local = 本地歌手和播放列表没有链接
menu-play-next = { $count ->
    [1] 下一首播放
   *[other] 下一首播放 { $count } 首歌曲
}
menu-add-to-queue = { $count ->
    [1] 添加到播放队列
   *[other] 将 { $count } 首歌曲添加到播放队列
}
menu-play-last = { $count ->
    [1] 最后播放
   *[other] 最后播放 { $count } 首歌曲
}
menu-delete-track-files = { $count ->
    [1] 删除歌曲文件
   *[other] 删除 { $count } 个歌曲文件
}
menu-add-to-playlist = { $count ->
    [1] 添加到播放列表
   *[other] 将 { $count } 首歌曲添加到播放列表
}

# smart rules
smart-rules-create-title = 新建智能播放列表
smart-rules-edit-title = 智能规则
smart-rules-loading = 正在从服务器读取规则…
smart-rules-saving = 正在保存…
smart-rules-failed-title = 无法读取规则
smart-rules-match-all = 满足全部
smart-rules-match-any = 满足任一
smart-rules-match-toggle = 满足以下全部规则，或其中任一规则
smart-rules-of-following = 以下条件
smart-rules-add-condition = 添加条件
smart-rules-add-group = 添加分组
smart-rules-remove-group = 移除此分组
smart-rules-remove-condition = 移除此规则
smart-rules-empty-group = 这里还没有规则
smart-rules-field = 字段
smart-rules-custom-field = 自定义字段
smart-rules-custom-field-pick = 自定义字段…
smart-rules-custom-field-placeholder = 标签名称
smart-rules-operator = 运算符
smart-rules-value-placeholder = 值
smart-rules-range-and = 至
smart-rules-true = 是
smart-rules-false = 否
smart-rules-unknown-note = 按服务器发送的原样保留
smart-rules-synced-title = 此播放列表从文件同步
smart-rules-synced-message = 下次扫描可能会覆盖在此处所做的修改。
smart-rules-sort-label = 排序依据
smart-rules-sort-placeholder = title、dateloved、random…
smart-rules-order-none = 不指定方向
smart-rules-order-asc = 升序
smart-rules-order-desc = 降序
smart-rules-order-toggle = 排序方向
smart-rules-limit-label = 数量上限
smart-rules-limit-placeholder = 全部匹配项
smart-rules-problem-empty-group = 该分组中没有规则
smart-rules-problem-missing-field = 该条件未指定字段
smart-rules-problem-range = 范围需要下限和上限
smart-rules-problem-days = 天数需要填写数字
smart-rules-problem-playlist = 播放列表规则需要选择播放列表
smart-rules-problem-truth = 该规则需要一个真假值
smart-rules-problem-compared = 该值不符合此规则
smart-rules-problem-boolean = 布尔字段需要一个真假值
smart-rules-problem-bad-order = 排序方向只能是 asc 或 desc

# playlist editor
playlist-name-placeholder = 播放列表名称
playlist-create-title = 创建播放列表
playlist-create-shelf = 保存到
playlist-edit-title = 编辑播放列表
playlist-cover-choose = 选择图片
playlist-cover-remove = 移除封面
playlist-cover-unopenable = Tafla 无法打开此文件
playlist-cover-too-large = 这张图片超过 40 MB
playlist-cover-not-a-picture = 此文件不是 JPEG、PNG 或 WebP 图片

# cover viewer
playlist-delete-title = 删除播放列表
folder-name-placeholder = 文件夹名称
folder-create-title = 创建文件夹
folder-rename-title = 重命名文件夹
folder-delete-title = 删除文件夹
folder-delete-confirm = 删除“{ $name }”？其中的播放列表会保留在你的音乐库中。
playlist-again-title = 再次添加？
playlist-again-confirm = 这首歌曲已在“{ $name }”中。要再添加一份吗？
playlist-again-add = 再次添加

# station editor
station-create = 新建电台
station-create-title = 新建网络电台
station-edit-title = 编辑网络电台
station-delete-title = 移除网络电台
station-name = 名称
station-name-placeholder = 电台名称
station-name-missing = 请为电台命名
station-address = 串流地址
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = 请输入以 http:// 或 https:// 开头的地址
station-homepage = 网站
station-homepage-placeholder = 可选
station-cover = 台标
station-cover-placeholder = 图片地址（可选）
station-cover-choose = 选择图片
station-play = 播放
station-website = 打开网站
station-copy-address = 复制串流地址
station-edit = 编辑
station-remove = 移除
stations-import = 导入电台
stations-export = 导出电台
menu-import-stations = 导入电台…
menu-export-stations = 导出电台…

# confirm

# cover viewer
cover-view = 查看封面
cover-zoom-in = 放大
cover-zoom-out = 缩小
cover-zoom-fit = 适应窗口
cover-copy-address = 复制图片地址

# confirm
confirm-delete-track-files-title = 删除歌曲文件？
confirm-delete-track-files = { $count ->
    [1] 文件将从磁盘上永久删除。此操作无法撤销。
   *[other] 这 { $count } 个文件将从磁盘上永久删除。此操作无法撤销。
    }
confirm-uninstall-widevine-title = 卸载 Widevine 模块？
confirm-uninstall-widevine = Tafla 将删除从 Google 下载的副本。在重新下载之前，{ -protected-tracks }将无法播放。
confirm-remove-soloist-title = 移除 Soloist？
confirm-remove-soloist = Tafla 将删除 Soloist 程序、你的 API 密钥及其登录信息。Spotify 将改回使用内置播放器。
confirm-remove-downloads-title = 移除所有下载？
confirm-remove-downloads = 你从所有服务下载的歌曲都将从此电脑上删除。在重新下载之前，它们将改为在线串流。
confirm-delete-named = 删除“{ $name }”？此操作无法撤销。
confirm-delete-comment-title = 删除此评论？
confirm-delete-comment = 所有人都将无法再在这首歌曲下看到它。此操作无法撤销。
confirm-open-website-title = 打开网站？
confirm-open-website = 将在浏览器中打开 { $url }。
confirm-continue = 继续
confirm-leave-playlist-title = 退出此播放列表？
confirm-leave-playlist = 你将不再参与“{ $name }”。只有再次收到邀请才能重新加入。
confirm-remove-copies-title = 移除所有副本？
confirm-remove-copies = { $count ->
    [1] 将从播放列表中移除 { $count } 个副本，而不仅是你选中的项目。
   *[other] 你所选歌曲的全部 { $count } 个副本都将从播放列表中移除，而不仅是选中的项目。
}
confirm-remove-copies-all = 全部移除
confirm-discard-theme-title = 放弃未保存的主题？
confirm-discard-theme = 你对“{ $name }”所做的更改将丢失。

# copying a playlist to another service
menu-copy-to-service = 复制到其他服务
transfer-title = 复制到其他服务
transfer-choose = 要将“{ $name }”复制到哪里？Tafla 会在那里查找每首歌曲，并在创建任何内容之前向你展示结果。
transfer-no-targets = 请先登录另一个服务，或添加音乐文件夹。目前还不能复制到 Deezer。
transfer-accounts = 打开账户
transfer-opening = 正在准备…
transfer-looking = 正在查找“{ $name }”中的歌曲（{ $service }）
transfer-copying = 正在将歌曲添加到“{ $name }”（{ $service }）
transfer-progress = { $done } / { $all }
transfer-slowed = { $service } 要求暂缓请求，Tafla 会稍等片刻。
transfer-all = 全部 { $count }
transfer-found = 已找到 { $count }
transfer-unsure = 不确定 { $count }
transfer-missing = 未找到 { $count }
transfer-left-out = 已跳过 { $count }
transfer-filter = 要显示的歌曲
transfer-name = 新播放列表的名称
transfer-review = 复制“{ $name }”之前，请检查歌曲（{ $service }）。你的播放列表将保持不变。
transfer-private = 新播放列表将设为私密。
transfer-visibility = Tafla 无法设置谁能看到 { $service } 上的播放列表，请在复制后前往那里检查。
transfer-single = 重复的歌曲在那里只会添加一次。
transfer-limit = { $service } 上的播放列表最多容纳 { $count } 首歌曲，因此只会添加前 { $count } 首。
transfer-unsure-note = { $count ->
   *[other] Tafla 对 { $count } 首歌曲不确定，除非你接受，否则不会复制。
}
transfer-accept-unsure = 接受所有不确定的歌曲
transfer-create = { $count ->
   *[other] 创建包含 { $count } 首歌曲的播放列表
}
transfer-accept = 使用这首歌曲
transfer-other = 选择其他匹配歌曲
transfer-leave-out = 跳过
transfer-bring-back = 恢复
transfer-nothing = 未找到
transfer-unchecked = 无法检查
transfer-skipped = 已跳过
transfer-doubt-title = 标题不同？
transfer-doubt-artist = 歌手不同？
transfer-doubt-guest = 合作歌手不同？
transfer-doubt-version = 版本不同？
transfer-doubt-length = 时长不同
transfer-doubt-explicit = 洁净版还是露骨版？
transfer-picker = 为“{ $name }”选择匹配歌曲
transfer-search-placeholder = 按歌手和标题搜索
transfer-search = 搜索
transfer-search-empty = 未找到任何内容。请换个关键词试试。
transfer-choices = 找到的歌曲
transfer-choose-this = 选择
transfer-chosen = 已选择
transfer-back = 返回列表
transfer-hide = 在后台继续
transfer-stop = 停止
transfer-continue = 继续
transfer-end = 到此为止
transfer-paused-busy = { $service } 暂时不再接受请求。请等待几分钟后继续。
transfer-paused-offline = 无法连接到 { $service }。请检查网络连接后继续。
transfer-paused-signed-out = { $service } 需要你重新登录。请在设置中登录后继续。
transfer-paused-refused = { $service } 拒绝了上一个请求，因此 Tafla 已停止。
transfer-paused-empty = 这里没有可复制的歌曲。
transfer-paused-stopped = 你已停止复制。
transfer-paused-interrupted = 复制完成前 Tafla 已关闭。
transfer-kept = “{ $name }”中已有 { $done } / { $all } 首歌曲。继续后只会添加其余歌曲，不会重复添加。
transfer-done = { $count ->
   *[other] 已将 { $count } 首歌曲复制到“{ $name }”（{ $service }）。
}
transfer-refused = { $service } 未接受：{ $songs }
transfer-refused-more = { $service } 未接受 { $songs } 以及另外 { $count } 首歌曲
transfer-short = { $count ->
   *[other] { $service } 显示的歌曲比 Tafla 添加的少 { $count } 首。请前往那里检查播放列表。
}
transfer-exposed = Tafla 无法将播放列表设为私密。请在 { $service } 上检查谁能看到它。
transfer-open = 打开播放列表

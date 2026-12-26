# track menu
menu-new-playlist = 新しいプレイリスト
menu-remove-copies-from-playlist = { $count ->
    [1] プレイリストから削除
   *[other] 重複する{ $count }件をすべてプレイリストから削除
}
menu-new-folder = 新しいフォルダ
menu-import-playlist = プレイリストをインポート…
menu-playlist-from-folder = フォルダからプレイリストを作成…
menu-no-playlists = プレイリストがありません
menu-search-playlists = プレイリストを検索
menu-search-folders = フォルダを検索
menu-save-library = ライブラリ
menu-add-to-library = お気に入りに追加
menu-remove-from-library = お気に入りから削除
menu-side-like = { $name } のお気に入りに追加
menu-side-unlike = { $name } のお気に入りから削除
menu-remove-tracks-from-playlist = { $count }曲をプレイリストから削除
menu-remove-tracks-from-history = { $count }曲を履歴から削除
menu-download = ダウンロード
menu-remove-download = ダウンロードを削除
menu-downloading = ダウンロード中。クリックで停止
menu-start-radio = ラジオを開始
menu-repost = リポスト
menu-unrepost = リポストを取り消す
menu-follow-person = この人をフォロー
menu-unfollow-person = この人のフォローを解除
menu-follow-checking = フォローしているか確認しています…
menu-go-to-album = アルバムを表示
menu-go-to-artist = アーティストを表示
menu-go-to-playlist = プレイリストを表示
menu-go-to-folder = フォルダを表示
menu-move-to-folder = フォルダに移動
menu-folder-top = フォルダなし
menu-view-details = 詳細を表示
menu-open-in-apple-music = Apple Music で開く
menu-copy-link = リンクをコピー
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = sono.rs を通じてどのサービスでも開ける
menu-copy-local-path = ローカルパス
menu-select-all = すべて選択
menu-remove-from-queue = 再生キューから削除
menu-export-playlist = プレイリストをエクスポート…
menu-add-playlist-to-library = ライブラリに追加
menu-remove-playlist-from-library = ライブラリから削除
menu-make-playlist-public = 公開する
menu-make-playlist-private = 非公開にする
menu-play-artist = アーティストを再生
menu-play-album = アルバムを再生
menu-play-playlist = プレイリストを再生
menu-play-from = 再生元
menu-find-copy = 別のサービスで探す
menu-play-station = ステーションを再生

# playlist editor
menu-copy-link-none = 共有できるリンクがありません
menu-copy-link-local = ローカルのアーティストとプレイリストにはリンクがありません
menu-play-next = { $count ->
    [1] 次に再生
   *[other] { $count }曲を次に再生
}
menu-add-to-queue = { $count ->
    [1] 再生キューに追加
   *[other] { $count }曲を再生キューに追加
}
menu-play-last = { $count ->
    [1] 最後に再生
   *[other] { $count }曲を最後に再生
}
menu-delete-track-files = { $count ->
    [1] 曲ファイルを削除
   *[other] { $count }個の曲ファイルを削除
}
menu-add-to-playlist = { $count ->
    [1] プレイリストに追加
   *[other] { $count }曲をプレイリストに追加
}

# smart rules
smart-rules-create-title = 新しいスマートプレイリスト
smart-rules-edit-title = スマートルール
smart-rules-loading = サーバーからルールを読み込んでいます…
smart-rules-saving = 保存中…
smart-rules-failed-title = ルールを読み込めませんでした
smart-rules-match-all = すべての条件
smart-rules-match-any = いずれかの条件
smart-rules-match-toggle = これらのルールすべてに一致させるか、いずれかに一致させるか
smart-rules-of-following = に一致
smart-rules-add-condition = 条件を追加
smart-rules-add-group = グループを追加
smart-rules-remove-group = このグループを削除
smart-rules-remove-condition = このルールを削除
smart-rules-empty-group = ルールはまだありません
smart-rules-field = 項目
smart-rules-custom-field = カスタム項目
smart-rules-custom-field-pick = カスタム項目…
smart-rules-custom-field-placeholder = タグ名
smart-rules-operator = 演算子
smart-rules-value-placeholder = 値
smart-rules-range-and = ～
smart-rules-true = はい
smart-rules-false = いいえ
smart-rules-unknown-note = サーバーから届いたまま保持しています
smart-rules-synced-title = このプレイリストはファイルから同期されます
smart-rules-synced-message = ここで加えた変更は、次回のスキャンで上書きされることがあります。
smart-rules-sort-label = 並べ替え
smart-rules-sort-placeholder = title、dateloved、random…
smart-rules-order-none = 指定なし
smart-rules-order-asc = 昇順
smart-rules-order-desc = 降順
smart-rules-order-toggle = 並べ替えの方向
smart-rules-limit-label = 上限
smart-rules-limit-placeholder = 一致するものすべて
smart-rules-problem-empty-group = グループにルールがありません
smart-rules-problem-missing-field = 条件に項目が指定されていません
smart-rules-problem-range = 範囲には下限と上限が必要です
smart-rules-problem-days = 日数には数値が必要です
smart-rules-problem-playlist = プレイリストのルールにはプレイリストが必要です
smart-rules-problem-truth = このルールには真偽値が必要です
smart-rules-problem-compared = 値がルールに合いません
smart-rules-problem-boolean = 真偽値の項目には真偽値が必要です
smart-rules-problem-bad-order = 順序は asc か desc です

# playlist editor
playlist-name-placeholder = プレイリスト名
playlist-create-title = プレイリストを作成
playlist-create-shelf = 保存先
playlist-edit-title = プレイリストを編集
playlist-cover-choose = 画像を選択
playlist-cover-remove = カバーを削除
playlist-cover-unopenable = このファイルを開けません
playlist-cover-too-large = この画像は 40 MB を超えています
playlist-cover-not-a-picture = このファイルは JPEG、PNG、WebP の画像ではありません

# cover viewer
playlist-delete-title = プレイリストを削除
folder-name-placeholder = フォルダ名
folder-create-title = フォルダを作成
folder-rename-title = フォルダの名前を変更
folder-delete-title = フォルダを削除
folder-delete-confirm = 「{ $name }」を削除しますか？中のプレイリストはライブラリに残ります。
playlist-again-title = もう一度追加しますか？
playlist-again-confirm = この曲は既に「{ $name }」にあります。もう一度追加しますか？
playlist-again-add = 再度追加

# station editor
station-create = 新しいラジオ局
station-create-title = 新しいラジオ局
station-edit-title = ラジオ局を編集
station-delete-title = ラジオ局を削除
station-name = 名前
station-name-placeholder = ラジオ局名
station-name-missing = ラジオ局の名前を入力してください
station-address = ストリームのアドレス
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = http:// または https:// で始まるアドレスを入力してください
station-homepage = ウェブサイト
station-homepage-placeholder = 任意
station-cover = ロゴ
station-cover-placeholder = 画像のアドレス（任意）
station-cover-choose = 画像を選択
station-play = 再生
station-website = ウェブサイトを開く
station-copy-address = ストリームのアドレスをコピー
station-edit = 編集
station-remove = 削除
stations-import = ラジオ局をインポート
stations-export = ラジオ局をエクスポート
menu-import-stations = ラジオ局をインポート…
menu-export-stations = ラジオ局をエクスポート…

# confirm

# cover viewer
cover-view = カバーを表示
cover-zoom-in = 拡大
cover-zoom-out = 縮小
cover-zoom-fit = ウィンドウに合わせる
cover-copy-address = 画像のアドレスをコピー

# confirm
confirm-delete-track-files-title = 曲ファイルを削除しますか？
confirm-delete-track-files = { $count ->
    [1] ファイルはディスクから完全に削除されます。この操作は取り消せません。
   *[other] { $count }個のファイルはディスクから完全に削除されます。この操作は取り消せません。
    }
confirm-uninstall-widevine-title = Widevine モジュールをアンインストールしますか？
confirm-uninstall-widevine = Google からダウンロードしたコピーを削除します。再度ダウンロードするまで { -protected-tracks }は再生できません。
confirm-remove-soloist-title = Soloist を削除しますか？
confirm-remove-soloist = Soloist のプログラム、API キー、サインイン情報を削除します。Spotify は内蔵プレイヤーでの再生に戻ります。
confirm-remove-downloads-title = すべてのダウンロードを削除しますか？
confirm-remove-downloads = ダウンロードした曲は、どのサービスのものもすべてこのコンピューターから削除されます。もう一度ダウンロードするまではストリーミングで再生されます。
confirm-delete-named = 「{ $name }」を削除しますか？この操作は取り消せません。
confirm-delete-comment-title = このコメントを削除しますか？
confirm-delete-comment = コメントは曲から削除され、ほかの人にも表示されなくなります。この操作は取り消せません。
confirm-open-website-title = ウェブサイトを開きますか？
confirm-open-website = { $url } をブラウザで開きます。
confirm-continue = 続ける
confirm-leave-playlist-title = このプレイリストから退出しますか？
confirm-leave-playlist = 「{ $name }」の参加者ではなくなります。もう一度招待されない限り、戻ることはできません。
confirm-remove-copies-title = すべてのコピーを削除しますか？
confirm-remove-copies = { $count ->
    [1] 選んだ行だけでなく、{ $count }件のコピーがプレイリストから削除されます。
   *[other] 選んだ行だけでなく、選んだ曲のコピー{ $count }件すべてがプレイリストから削除されます。
}
confirm-remove-copies-all = すべて削除
confirm-discard-theme-title = 保存していないテーマを破棄しますか？
confirm-discard-theme = 「{ $name }」への変更は失われます。

# copying a playlist to another service
menu-copy-to-service = 別のサービスにコピー
transfer-title = 別のサービスにコピー
transfer-choose = 「{ $name }」をどこにコピーしますか？Tafla がコピー先ですべての曲を探し、作成する前に結果を表示します。
transfer-no-targets = 先に別のサービスにサインインするか、音楽フォルダを追加してください。Deezer へのコピーにはまだ対応していません。
transfer-accounts = アカウント設定を開く
transfer-opening = 準備しています…
transfer-looking = 「{ $name }」の曲を探しています（{ $service }）
transfer-copying = 「{ $name }」に曲を追加しています（{ $service }）
transfer-progress = { $done } / { $all }
transfer-slowed = { $service } から間隔を空けるよう求められたため、Tafla は少し待っています。
transfer-all = すべて { $count }
transfer-found = 一致 { $count }
transfer-unsure = 要確認 { $count }
transfer-missing = 該当なし { $count }
transfer-left-out = 除外 { $count }
transfer-filter = 表示する曲
transfer-name = 新しいプレイリストの名前
transfer-review = 「{ $name }」をコピーする前に曲を確認してください（{ $service }）。元のプレイリストは変更されません。
transfer-private = 新しいプレイリストは非公開になります。
transfer-visibility = Tafla では { $service } のプレイリストの公開範囲を設定できないため、コピー後に { $service } で確認してください。
transfer-single = 重複している曲は1回だけ追加されます。
transfer-limit = { $service } のプレイリストに入るのは最大{ $count }曲のため、最初の{ $count }曲だけが追加されます。
transfer-unsure-note = Tafla が一致を確信できない{ $count }曲は、承認しない限り除外されます。
transfer-accept-unsure = 要確認の曲をすべて承認
transfer-create = { $count }曲のプレイリストを作成
transfer-accept = この曲を使う
transfer-other = 別の候補を選ぶ
transfer-leave-out = 除外
transfer-bring-back = 戻す
transfer-nothing = 見つかりません
transfer-unchecked = 確認できませんでした
transfer-skipped = 除外済み
transfer-doubt-title = タイトルが違う？
transfer-doubt-artist = アーティストが違う？
transfer-doubt-guest = ゲストが違う？
transfer-doubt-version = バージョンが違う？
transfer-doubt-length = 長さが違う
transfer-doubt-explicit = 露骨な表現の有無が違う？
transfer-picker = 「{ $name }」に一致する曲を選択
transfer-search-placeholder = アーティストとタイトルで検索
transfer-search = 検索
transfer-search-empty = 見つかりませんでした。別の言葉でお試しください。
transfer-choices = 見つかった曲
transfer-choose-this = 選択
transfer-chosen = 選択済み
transfer-back = リストに戻る
transfer-hide = バックグラウンドで続ける
transfer-stop = 停止
transfer-continue = 続ける
transfer-end = ここで終了
transfer-paused-busy = { $service } は現在、これ以上のリクエストを受け付けていません。数分待ってから続けてください。
transfer-paused-offline = { $service } に接続できません。接続を確認してから続けてください。
transfer-paused-signed-out = { $service } にもう一度サインインする必要があります。設定でサインインしてから続けてください。
transfer-paused-refused = { $service } が直前のリクエストを拒否したため、Tafla はコピーを中断しました。
transfer-paused-empty = コピーする曲がありません。
transfer-paused-stopped = コピーを停止しました。
transfer-paused-interrupted = コピーが終わる前に Tafla が終了しました。
transfer-kept = 「{ $name }」には{ $all }曲中{ $done }曲が入っています。続けると残りの曲だけを追加し、重複はしません。
transfer-done = { $count }曲を「{ $name }」にコピーしました（{ $service }）。
transfer-refused = { $service } が受け付けなかった曲: { $songs }
transfer-refused-more = { $service } が受け付けなかった曲: { $songs }、ほか{ $count }曲
transfer-short = { $service } に表示される曲が、Tafla が追加した数より{ $count }曲少なくなっています。{ $service } でプレイリストを確認してください。
transfer-exposed = Tafla はプレイリストを非公開にできませんでした。{ $service } で公開範囲を確認してください。
transfer-open = プレイリストを開く

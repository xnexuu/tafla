members-title = メンバー
members-empty = セッションを開始するか参加すると、一緒に聴いている人がここに表示されます
members-picked = 再生中の曲を追加しました
members-listens-on = { $name }（{ $service } で再生中）

participants-title = 参加者
participants-open = 参加者を表示
participants-two = { $first }、{ $second }
participants-more = { $first }、{ $second }、ほか{ $others }人
participants-you = { $name }（あなた）
participants-creator = 作成者
participants-contributor = 共同編集者
participants-viewer = 再生のみ
participants-added = { $count ->
    [0] 追加した曲なし
   *[other] { $count }曲
}
participants-profile = プロフィールを開く
participants-incomplete = まだ何も追加していない人は、ここに表示されないことがあります。
participants-open-in = { $service } で開く
playlist-invite = 招待リンクをコピー
playlist-leave = プレイリストから退出

# login
login-restoring = 保存されたセッションを確認しています…
login-authorizing = ブラウザでの承認を待っています…
login-browser-confirmed = サインインが完了しました。Tafla に戻ってください。
login-signed-in = { $name } としてサインイン中
login-failed-title = サインインに失敗しました
login-window-title = { $provider } にサインイン
challenge-window-title = { $provider } でロボットではないことを確認
login-problem-region = 現在いる国からは Spotify のセッションを開始できません。居住国からサインインするか、Spotify アカウントの国設定を変更してください。
login-problem-credentials = このサービスに保存されたセッションは無効になっています。続けるにはもう一度サインインしてください。
login-problem-password = サーバーがユーザー名とパスワードを受け付けませんでした。確認してもう一度お試しください。
login-problem-server = そのサーバーに接続できませんでした。アドレスとポート、サーバーが起動していること、https のアドレスの場合は証明書が信頼されていることを確認してください。
login-problem-network = 音楽サービスに接続できませんでした。インターネット接続を確認してもう一度お試しください。
login-problem-blocked = 音楽サービスがお使いのネットワークからの接続を拒否しています。VPN を使っている場合は、別のサーバーに切り替えるかオフにしてください。
login-problem-cancelled = ブラウザでサインインが承認されなかったか、時間切れになりました。最初からやり直してください。
login-problem-refused = Spotify がサインインを拒否しました。しばらく待ってからもう一度お試しください。
login-problem-window = サインインウィンドウを開けませんでした。Microsoft Edge WebView2 が必要です。Microsoft の Web サイトから WebView2 をインストールまたは更新するか、Cookie の手動貼り付けを選んでください。
login-problem-premium = Tafla は Spotify Premium でストリーミングしますが、このアカウントは Premium プランに加入していません。続けるには Premium アカウントでサインインしてください。
login-problem-subscription = この Apple ID には有効なサブスクリプションがありません。
login-subscription-check = Apple Music を確認
login-sign-in = { $provider } でサインイン
login-connect-cookies = Cookie を手動で貼り付け
login-cookie-open = { $provider } を開く
login-cookie-submit = 続行
login-cookie-hint = Cookie リクエストヘッダーをここに貼り付け
login-cookie-step-1 = music.youtube.com を開き、サインインしていることを確認します。シークレット ウィンドウが最適です。
login-cookie-step-2 = F12 を押して Network タブを開き、ページを再読み込みします。
login-cookie-step-3 = 「browse」または「next」という名前のリクエストを選択します。
login-cookie-step-4 = Headers の Request Headers にある Cookie を右クリックし、その値をコピーします。
login-cookie-step-note = SAPISID と __Secure-3PAPISID を含め、値全体を貼り付けてください。
login-cookie-header-title = サインインを完了するには { $provider } の Cookie を貼り付けてください
login-cookie-apple-step-3 = { $site } へのリクエストをどれか選択します。
login-cookie-apple-note = { $cookie } を含め、値全体を貼り付けてください。
login-cookie-named-title = サインインを完了するには { $provider } の Cookie を貼り付けてください
login-cookie-named-hint = Cookie の値をここに貼り付け
login-cookie-named-step-1 = { $site } を開き、サインインしていることを確認します。
login-cookie-named-step-2 = F12 を押し、Firefox では Storage タブ、Chrome では Application タブを開きます。
login-cookie-named-step-3 = Cookies を展開して { $site } を選び、{ $cookie } という名前の Cookie を探します。
login-cookie-named-step-4 = その値をダブルクリックしてコピーします。
login-cookie-named-note = { $cookie } の値だけで十分です。Network タブからコピーした Cookie ヘッダー全体でも構いません。
login-guest-title = ゲストモード
login-guest-use = ゲストモードを使う
login-device-code = { $url } でこのコードを入力してください
login-server-title = Subsonic サーバーに接続
login-server-detail = Navidrome、Gonic、またはその他の OpenSubsonic サーバー。
login-subsonic-hint = Navidrome、Gonic、その他の OpenSubsonic サーバー向け。
login-server-hint = https://music.example.com
login-jellyfin-title = Jellyfin に接続
login-jellyfin-detail = Jellyfin のアカウントでサインインしてください。
login-quick-connect = Quick Connect でサインイン
login-username-hint = ユーザー名
login-password-hint = パスワード
login-server-submit = サインイン
login-server-edit-title = サーバーを編集
login-password-keep = 現在のパスワードをそのまま使う場合は、空欄にしてください。
login-connection-name = 名前
login-connection-name-hint = 自宅サーバー
login-account-title = アカウントを選択
login-account-detail = このセッションは複数の Google アカウントにサインインしています。Tafla が使うアカウントを選んでください。
login-profile-title = プロフィールを選択
login-profile-detail = このアカウントには複数のプロフィールがあります。Tafla が使うものを選んでください。
login-server-pick-title = サーバーを選択
login-server-pick-detail = この Plex アカウントは複数のサーバーを利用できます。Tafla が再生に使うものを選んでください。
login-library-title = 音楽ライブラリを選択
login-library-detail = このサーバーには複数の音楽ライブラリがあります。Tafla に表示するものを選んでください。
login-choose-title = { $provider } にサインイン
login-choose-detail = { $provider } へのサインイン方法を選んでください。
login-providers = 音楽サービス
login-welcome-title = Tafla へようこそ
login-welcome-detail = サービスはあとから設定で追加できます。
login-headline = すべての音楽をここに
login-spotify-detail = Spotify Premium のアカウントを接続してください。サインインはブラウザで、Spotify のページから行います。
login-connect-spotify = Spotify に接続
login-other-services = その他のサービス
login-or = または
login-offline-title = オフライン
login-offline-use = オフラインで続ける

# album and playlist pages

# playlist folder page
folder-empty = このフォルダは空です
folder-missing = このフォルダはもうライブラリにありません

# artist page
artist-eyebrow = アーティスト
artist-monthly-listeners = { $count ->
   *[other] 月間リスナー { $value }人
}
artist-followers = { $count ->
   *[other] フォロワー { $value }人
}
artist-popular = 人気の曲
artist-popular-empty = このアーティストにはまだ再生できる曲がありません
artist-favorite-songs = お気に入りの曲
artist-favorite-songs-count = { $count ->
   *[other] お気に入りに { $count }曲
}
artist-releases = リリース
release-countdown-heading = リリースまでのカウントダウン
release-countdown-left = リリースまで{ $days }日{ $hours }時間{ $minutes }分{ $seconds }秒
release-countdown-days = 日
release-countdown-hours = 時間
release-countdown-minutes = 分
release-countdown-seconds = 秒
artist-filter-all = すべて
artist-filter-singles = シングル
artist-filter-eps = EP
artist-playlists = プレイリスト
artist-appears-on = 参加作品
album-also-like = おすすめ
album-more-by = { $artist } のその他の作品
album-similar-artists = 似ているアーティスト
album-label = ℗ { $label }
album-disc = ディスク { $number }
album-disc-work = ディスク { $number } · { $work }
album-other-tracks = その他の曲

# user profile page
user-eyebrow = プロフィール
user-followers = { $count ->
   *[other] フォロワー { $value }人
}
user-following = { $count ->
   *[other] フォロー中 { $value }人
}
user-follow = フォロー
user-followed = フォロー中
user-unfollow = フォロー解除
user-playlists = 公開プレイリスト
user-playlists-empty = 公開プレイリストはまだありません

# home page
home-greeting-morning = おはようございます
home-greeting-afternoon = こんにちは
home-greeting-evening = こんばんは
home-quick-picks = クイックピック
home-quick-picks-empty = 何曲かお気に入りに追加するとここに表示されます
home-recently-added = 最近追加した項目
home-newest-releases = 最新リリース
home-recently-played = 最近再生した項目
home-suggested = 新しく出会う曲
home-most-played = よく再生した項目
home-favorite-albums = お気に入りのアルバム
home-artists = アーティスト
home-collection-albums = コレクションのアルバム

# powerbar (quick search)
powerbar-title = クイック検索
powerbar-open = 開く
powerbar-queue = 再生キューに追加
powerbar-song = 曲を表示
powerbar-mine = ライブラリ内
powerbar-others = { $name } 内

# search page
search-placeholder = 何を聴きたいですか？
search-browse = ブラウズ
search-submit = 検索
search-open-link = Tafla でリンクを開く
search-recent = 最近の検索
search-forget = 履歴から削除
genre-empty = ここにはまだ何もありません
genre-featured = 注目
search-best-match = ベストマッチ
search-no-matches = 一致する項目がありません
search-results = 検索結果
search-artists = アーティスト
search-albums-playlists = アルバムとプレイリスト
search-songs-stations = 曲とラジオ局
search-services = この結果に含まれるサービス
search-also-on = { $name } にもあります
search-plays-from = { $name } から再生
search-services-all = すべて
search-service-count = { $name } · { $count }
search-service-asking = { $name } を検索しています…
search-service-waiting = まだ検索しています…
search-service-found = { $name }：{ $count ->
    [0] 見つかりませんでした
   *[other] { $count }件
}
search-service-lost = 現在 { $name } に接続できません。クリックして再試行
search-service-checked = { $name } が人間であることの確認を求めています。クリックして確認する
search-tag = { $kind } ·
search-saved =
    { $count ->
       *[other] ライブラリに { $count }曲
    }

# song page
song-eyebrow = 曲
song-view-album = アルバムを表示
song-on-album = 「{ $album }」の収録曲
song-similar = 似ている曲
song-waveform = 波形
song-yours = あなたの記録
song-yours-plays = { $count }回再生
song-yours-liked = お気に入りに追加: { $date }
song-yours-playlists = 自分のプレイリストに追加済み
song-show-in-folder = フォルダで表示
song-album-artist = アルバムアーティスト
song-streams-count = { $shown }回再生
song-description = 説明
song-position = 再生位置
song-label = レーベル
song-credits = クレジット
song-performed-by = 演奏者
song-credits-performance = パフォーマー
song-credits-writing = 作詞・作曲
song-credits-production = 制作・エンジニアリング
song-credits-sources = 提供元
song-role-main-artist = メインアーティスト
song-role-featured-artist = フィーチャリングアーティスト
song-role-performer = パフォーマー
song-role-remixer = リミキサー
song-role-actor = 俳優
song-role-conductor = 指揮
song-role-orchestra = オーケストラ
song-role-composer = 作曲
song-role-lyricist = 作詞
song-role-writer = ソングライター
song-role-arranger = 編曲
song-role-producer = プロデューサー
song-role-co-producer = 共同プロデューサー
song-role-mixing-engineer = ミキシングエンジニア
song-role-mastering-engineer = マスタリングエンジニア
song-role-recording-engineer = レコーディングエンジニア
song-role-engineer = エンジニア
song-role-publisher = 音楽出版社
song-role-assistant-engineer = アシスタントエンジニア
song-role-executive-producer = エグゼクティブプロデューサー
song-role-vocalist = ボーカル
song-role-background-vocalist = バックグラウンドボーカル
song-role-programmer = プログラミング
song-role-soloist = ソリスト
song-role-choir = 合唱
song-role-chorus-master = 合唱指揮
song-role-concertmaster = コンサートマスター
song-tempo = テンポ
song-language = 言語
song-explicit = 露骨な表現あり
song-local = ローカルファイル
artist-about = アーティストについて
artist-about-fallback = アーティストの人気曲やリリースを見てみましょう。
artist-about-open = アーティストを表示
song-copyright = © { $notice }
track-row-name = { $artists } の { $title }

# tags
tags-edit-title = タグを編集
tags-sheet-song = 曲
tags-sheet-album = アルバム
tags-sheet-details = 詳細
tags-title = タイトル
tags-artist = アーティスト
tags-artists = アーティスト
tags-add-artist = アーティストを追加
tags-remove-artist = このアーティストを削除
tags-track = トラック番号
tags-track-total = リリースの曲数
tags-disc = ディスク番号
tags-disc-total = リリースのディスク数
tags-album = アルバム
tags-album-artist = アルバムアーティスト
tags-album-artists = アルバムアーティスト
tags-year = 年
tags-genre = ジャンル
tags-composer = 作曲者
tags-publisher = 発行元
tags-isrc = ISRC
tags-comment = コメント
tags-keep-dates = ファイルの日付を保持

# New releases
releases-eyebrow = フォロー中のアーティストから
releases-checking = アーティストを確認中: { $done } / { $total }
releases-filters = リリースの種類
releases-filter-albums = アルバム
releases-filter-singles = シングルと EP
releases-filter-compilations = コンピレーション
releases-filter-appears-on = 参加作品
releases-empty = この期間に、フォロー中のアーティストのリリースはありません。
releases-no-artists = アーティストをフォローすると、新しいリリースがここに表示されます。
releases-filtered = この種類のリリースはありません。
releases-not-loaded = ニューリリースを読み込めませんでした。
releases-load-more = さらに読み込む
releases-this-week = 今週
releases-last-week = 先週
releases-month = { $month ->
    [1] 1月
    [2] 2月
    [3] 3月
    [4] 4月
    [5] 5月
    [6] 6月
    [7] 7月
    [8] 8月
    [9] 9月
    [10] 10月
    [11] 11月
   *[12] 12月
}
releases-month-year = { $year }年{ releases-month }
releases-unsupported = このサービスはまだニューリリースに対応していません。
releases-guest = ゲストモードではニューリリースを利用できません。サインインしていないと、Tafla はフォロー中のアーティストを確認できません。
releases-offline = ニューリリースの読み込みを完了するには、オンラインに戻ってください。
releases-incomplete = 一部のアーティストのリリースを読み込めませんでした。

statistics-title = あなたの統計
statistics-periods = 期間
statistics-period-week = 週
statistics-period-month = 月
statistics-period-year = 年
statistics-period-all = 全期間
statistics-listened-week = 今週の再生時間
statistics-listened-month = 今月の再生時間
statistics-listened-year = 今年の再生時間
statistics-listened-all = 全期間の再生時間
statistics-hours = { $hours }時間{ $minutes }分
statistics-minutes = { $minutes }分
statistics-more = { $period ->
    [week] 先週
    [month] 先月
   *[year] 昨年
    }の同じ時点より{ $time }多い
statistics-less = { $period ->
    [week] 先週
    [month] 先月
   *[year] 昨年
    }の同じ時点より{ $time }少ない
statistics-same = { $period ->
    [week] 先週
    [month] 先月
   *[year] 昨年
    }の同じ時点と同じ
statistics-plays = 回再生
statistics-songs = 曲（重複を除く）
statistics-peak = よく聴く時間帯
statistics-chart-days = 日別の再生時間
statistics-chart-months = 月別の再生時間
statistics-chart-hours = 時間帯別の再生時間
statistics-bar = { $when }: { $time }、{ $plays }
statistics-top-artists = よく再生したアーティスト
statistics-top-songs = よく再生した曲
statistics-top-albums = よく再生したアルバム
statistics-empty = 集計するにはまだ再生が足りません
statistics-empty-detail = 何曲か聴くと、よく聴くアーティスト、曲、アルバムがここに表示されます。
statistics-not-loaded = 統計を読み込めませんでした。
statistics-note = Tafla で再生したものを集計します。ほかのデバイスでの再生は、Tafla を開いている間だけ対象になります。
statistics-note-since = { statistics-note }{ $date }から集計しています。
statistics-estimated = { $date }までの再生時間は、再生履歴からの推定です。
statistics-earlier = 前の期間
statistics-later = 次の期間
statistics-listened = 再生時間
statistics-listened-range = 再生時間: { $range }
statistics-day = { $month }{ $day }日（{ $weekday }）
statistics-with-year = { $year }年{ $when }
statistics-range-month = { $month }{ $from }日～{ $to }日
statistics-range-months = { $first }{ $from }日～{ $last }{ $to }日
statistics-range-full = { $from }～{ $to }
statistics-more-before = { $period ->
    [week] 前の週
    [month] 前の月
   *[year] 前の年
}より{ $time }多い
statistics-less-before = { $period ->
    [week] 前の週
    [month] 前の月
   *[year] 前の年
}より{ $time }少ない
statistics-same-before = { $period ->
    [week] 前の週
    [month] 前の月
   *[year] 前の年
}と同じ
statistics-share = { $period ->
    [week] この週全体
    [month] この月全体
    [year] この年全体
   *[all] 全期間
    }の{ $percent }%
statistics-back = 期間全体に戻る
statistics-back-hours = すべての時間帯に戻る
statistics-day-ahead = この日はまだ先です
statistics-month-ahead = この月はまだ先です
statistics-quiet = 静かなひととき
statistics-quiet-day = この日は何も再生していません。
statistics-quiet-then = この期間は何も再生していません。
statistics-quiet-hour = この時間帯は何も再生していません。
statistics-quiet-yet = まだ何も再生していません。何か再生すると、ここに表示されます。
statistics-open-history = 再生履歴を開く
statistics-show-songs = 曲のランキング全体を表示
statistics-open-day = この日を表示
statistics-order = 並び順
statistics-order-plays = 再生数
statistics-order-time = 時間
statistics-long-artists = 長く聴いたアーティスト
statistics-long-songs = 長く聴いた曲
statistics-long-albums = 長く聴いたアルバム
statistics-show-all = すべて表示（{ $count }）
statistics-play-top = トップ{ $count }を再生
statistics-save = プレイリストとして保存
statistics-days = { $count }日
statistics-streak = 連続で音楽を再生中。最長記録は{ $longest }
statistics-streak-record = 連続で音楽を再生中。最長記録です！
statistics-streak-longest = 音楽を続けて再生した最長記録
statistics-busiest = 最も長く聴いた日: { $time }
statistics-newcomers = 初めて聴いたアーティスト
song-fans = ファン
song-fans-boards = ファンランキング
song-fans-top = トップ
song-fans-first = 初期
song-fans-top-caption = 最も多く再生した人
song-fans-first-caption = { $days ->
    [1] リリース初日に最も多く再生した人
   *[other] リリースから{ $days }日間に最も多く再生した人
}
song-fan-plays = { $shown }回再生

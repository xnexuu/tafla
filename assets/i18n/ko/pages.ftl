members-title = 멤버
members-empty = 함께 듣는 사람을 보려면 세션을 시작하거나 참여하세요.
members-picked = 현재 재생 중인 곡을 재생 목록에 추가함
members-listens-on = { $name } ({ $service }에서 듣는 중)

participants-title = 참여자
participants-open = 참여자 보기
participants-two = { $first }님과 { $second }님
participants-more = { $first }님, { $second }님 외 { $others }명
participants-you = { $name } (나)
participants-creator = 만든 사용자
participants-contributor = 공동 작업자
participants-viewer = 듣기 가능
participants-added = { $count ->
    [0] 추가한 곡 없음
   *[other] { $count }곡
}
participants-profile = 프로필 열기
participants-incomplete = 곡을 추가하지 않은 사용자는 여기에 표시되지 않을 수 있습니다.
participants-open-in = { $service }에서 열기
playlist-invite = 초대 링크 복사
playlist-leave = 플레이리스트 나가기

# login
login-restoring = 저장된 세션 확인 중…
login-authorizing = 브라우저에서 인증을 기다리는 중…
login-browser-confirmed = 로그인이 완료되었습니다. Tafla로 돌아가도 됩니다.
login-signed-in = { $name }(으)로 로그인됨
login-failed-title = 로그인 실패
login-window-title = { $provider }에 로그인
challenge-window-title = { $provider }에 로봇이 아님을 증명
login-problem-region = 현재 계신 국가에서는 Spotify 세션을 열 수 없습니다. 거주 국가에서 로그인하거나 Spotify 계정의 국가 설정을 변경하세요.
login-problem-credentials = 이 서비스에 저장된 세션이 더 이상 유효하지 않습니다. 계속하려면 다시 로그인하세요.
login-problem-password = 서버에서 해당 사용자 이름과 비밀번호를 허용하지 않았습니다. 확인 후 다시 시도하세요.
login-problem-server = Tafla가 해당 서버에 연결할 수 없습니다. 주소와 포트, 서버가 실행 중인지, https 주소라면 인증서를 신뢰할 수 있는지 확인하세요.
login-problem-network = Tafla가 음악 서비스에 연결할 수 없습니다. 인터넷 연결을 확인하고 다시 시도하세요.
login-problem-blocked = 음악 서비스에서 현재 네트워크의 연결을 거부하고 있습니다. VPN을 사용 중인 경우 다른 서버를 시도하거나 VPN을 끄세요.
login-problem-cancelled = 브라우저에서 로그인이 승인되지 않았거나 시간이 초과되었습니다. 완료하려면 처음부터 다시 시작하세요.
login-problem-refused = Spotify가 로그인을 거부했습니다. 잠시 후 다시 시도하세요.
login-problem-window = 로그인 창을 열 수 없습니다. Microsoft Edge WebView2가 필요합니다. Microsoft 웹사이트에서 WebView2를 설치하거나 업데이트하세요. 또는 쿠키 수동 붙여넣기를 선택하세요.
login-problem-premium = Tafla는 Spotify Premium으로 스트리밍하지만 이 계정은 Premium이 아닙니다. 계속하려면 Premium 계정으로 로그인하세요.
login-problem-subscription = 이 Apple ID에 활성화된 구독이 없습니다.
login-subscription-check = Apple Music 확인
login-sign-in = { $provider }(으)로 로그인
login-connect-cookies = 쿠키 수동 붙여넣기
login-cookie-open = { $provider } 열기
login-cookie-submit = 계속
login-cookie-hint = 여기에 Cookie 요청 헤더를 붙여넣으세요.
login-cookie-step-1 = music.youtube.com을 열고 로그인되어 있는지 확인하세요. 시크릿 창을 사용하는 것이 가장 좋습니다.
login-cookie-step-2 = F12 키를 누르고 네트워크(Network) 탭을 연 다음 페이지를 새로고침하세요.
login-cookie-step-3 = 이름이 "browse" 또는 "next"인 요청을 선택하세요.
login-cookie-step-4 = 헤더(Headers)에서 요청 헤더(Request Headers) 아래의 Cookie를 찾아 마우스 오른쪽 버튼으로 클릭하고 값을 복사하세요.
login-cookie-step-note = SAPISID 및 __Secure-3PAPISID를 포함한 전체 값을 붙여넣어야 합니다.
login-cookie-header-title = 로그인을 완료하려면 { $provider } 쿠키를 붙여넣으세요.
login-cookie-apple-step-3 = { $site }에 대한 아무 요청이나 선택하세요.
login-cookie-apple-note = { $cookie }을(를) 포함한 전체 값을 붙여넣어야 합니다.
login-cookie-named-title = 로그인을 완료하려면 { $provider } 쿠키를 붙여넣으세요.
login-cookie-named-hint = 여기에 쿠키 값을 붙여넣으세요.
login-cookie-named-step-1 = { $site }을(를) 열고 로그인되어 있는지 확인하세요.
login-cookie-named-step-2 = F12 키를 누르고 Firefox에서는 저장소(Storage) 탭을, Chrome에서는 애플리케이션(Application) 탭을 여세요.
login-cookie-named-step-3 = 쿠키(Cookies)를 확장하고 { $site }을(를) 선택한 다음 이름이 { $cookie }인 쿠키를 찾으세요.
login-cookie-named-step-4 = 해당 값을 두 번 클릭하여 복사하세요.
login-cookie-named-note = { $cookie } 값만 있어도 충분합니다. 네트워크 탭에서 복사한 전체 Cookie 헤더를 사용해도 됩니다.
login-guest-title = 게스트 모드
login-guest-use = 게스트 모드 사용
login-device-code = { $url }에서 이 코드를 입력하세요.
login-server-title = Subsonic 서버에 연결
login-server-detail = Navidrome, Gonic 또는 기타 OpenSubsonic 서버를 사용할 수 있습니다.
login-subsonic-hint = Navidrome, Gonic 및 기타 모든 OpenSubsonic 서버용입니다.
login-server-hint = https://music.example.com
login-jellyfin-title = Jellyfin에 연결
login-jellyfin-detail = Jellyfin 계정으로 로그인하세요.
login-quick-connect = Quick Connect로 로그인
login-username-hint = 사용자 이름
login-password-hint = 비밀번호
login-server-submit = 로그인
login-server-edit-title = 서버 편집
login-password-keep = 현재 비밀번호를 유지하려면 비워 두세요.
login-connection-name = 이름
login-connection-name-hint = 홈 서버
login-account-title = 계정 선택
login-account-detail = 이 세션에 두 개 이상의 Google 계정이 로그인되어 있습니다. Tafla에서 사용할 계정을 선택하세요.
login-profile-title = 프로필 선택
login-profile-detail = 이 계정에 두 개 이상의 프로필이 있습니다. Tafla에서 사용할 프로필을 선택하세요.
login-server-pick-title = 서버 선택
login-server-pick-detail = 이 Plex 계정은 두 개 이상의 서버를 사용할 수 있습니다. Tafla에서 재생할 서버를 선택하세요.
login-library-title = 음악 라이브러리 선택
login-library-detail = 이 서버에 두 개 이상의 음악 라이브러리가 있습니다. Tafla에 표시할 라이브러리를 선택하세요.
login-choose-title = { $provider }에 로그인
login-choose-detail = { $provider }에 로그인할 방법을 선택하세요.
login-providers = 음악 서비스
login-welcome-title = Tafla에 오신 것을 환영합니다!
login-welcome-detail = 나중에 설정에서 음악 서비스를 더 추가할 수 있습니다.
login-headline = 내 모든 음악
login-spotify-detail = Spotify Premium 계정을 연결하세요. 브라우저에서 열리는 Spotify 공식 페이지에서 로그인합니다.
login-connect-spotify = Spotify 연결
login-other-services = 다른 서비스
login-or = 또는
login-offline-title = 오프라인
login-offline-use = 오프라인으로 계속하기

# album and playlist pages

# playlist folder page
folder-empty = 이 폴더는 비어 있습니다.
folder-missing = 이 폴더는 더 이상 라이브러리에 없습니다.

# artist page
artist-eyebrow = 아티스트
artist-monthly-listeners = { $count ->
   *[other] 월간 리스너 { $value }명
}
artist-followers = { $count ->
   *[other] 팔로워 { $value }명
}
artist-popular = 인기 곡
artist-popular-empty = 이 아티스트의 재생 가능한 곡이 아직 없습니다.
artist-favorite-songs = 즐겨찾기한 곡
artist-favorite-songs-count = { $count ->
   *[other] 즐겨찾기에 있는 { $count }곡
}
artist-releases = 발매작
release-countdown-heading = 발매 카운트다운
release-countdown-left = 발매까지 { $days }일 { $hours }시간 { $minutes }분 { $seconds }초 남음
release-countdown-days = { $count ->
       *[other] 일
    }
release-countdown-hours = { $count ->
       *[other] 시간
    }
release-countdown-minutes = { $count ->
       *[other] 분
    }
release-countdown-seconds = { $count ->
       *[other] 초
    }
artist-filter-all = 전체
artist-filter-singles = 싱글
artist-filter-eps = EP
artist-playlists = 플레이리스트
artist-appears-on = 참여 앨범
album-also-like = 추천 앨범
album-more-by = { $artist }의 다른 발매작
album-similar-artists = 비슷한 아티스트
album-label = ℗ { $label }
album-disc = 디스크 { $number }
album-disc-work = 디스크 { $number } · { $work }
album-other-tracks = 기타 트랙

# user profile page
user-eyebrow = 프로필
user-followers = { $count ->
   *[other] 팔로워 { $value }명
}
user-following = { $count ->
   *[other] 팔로잉 { $value }명
}
user-follow = 팔로우
user-followed = 팔로잉
user-unfollow = 팔로우 취소
user-playlists = 공개 플레이리스트
user-playlists-empty = 공개 플레이리스트가 아직 없습니다.

# home page
home-greeting-morning = 좋은 아침입니다
home-greeting-afternoon = 좋은 오후입니다
home-greeting-evening = 좋은 저녁입니다
home-quick-picks = 빠른 선곡
home-quick-picks-empty = 몇 곡을 즐겨찾기에 추가하면 여기에 표시됩니다.
home-recently-added = 최근 추가됨
home-newest-releases = 최신 발매작
home-recently-played = 최근 재생한 항목
home-suggested = 새로 만날 곡
home-most-played = 가장 많이 재생한 항목
home-favorite-albums = 즐겨찾기한 앨범
home-artists = 아티스트
home-collection-albums = 내 컬렉션의 앨범

# powerbar (quick search)
powerbar-title = 빠른 검색
powerbar-open = 열기
powerbar-queue = 재생 목록에 추가
powerbar-song = 곡으로 이동
powerbar-mine = 내 라이브러리
powerbar-others = { $name } 검색 결과

# search page
search-placeholder = 어떤 음악을 듣고 싶으신가요?
search-browse = 모두 둘러보기
search-submit = 검색
search-open-link = Tafla에서 링크 열기
search-recent = 최근 검색어
search-forget = 기록에서 제거
genre-empty = 여기에 표시할 항목이 아직 없습니다.
genre-featured = 추천
search-best-match = 상위 결과
search-no-matches = 일치하는 항목 없음
search-results = 결과
search-artists = 아티스트
search-albums-playlists = 앨범 및 플레이리스트
search-songs-stations = 곡 및 라디오 방송국
search-services = 이 결과에 포함된 서비스
search-also-on = { $name }에도 있음
search-plays-from = { $name }에서 재생
search-services-all = 전체
search-service-count = { $name } · { $count }
search-service-asking = { $name }에서 검색 중…
search-service-waiting = 아직 검색 중…
search-service-found = { $name }: { $count ->
    [0] 결과 없음
   *[other] 결과 { $count }개
}
search-service-lost = 지금은 { $name }에 연결할 수 없습니다. 클릭하여 다시 시도하세요.
search-service-checked = { $name } 서비스에서 사람인지 확인하려고 합니다. 클릭하여 확인하세요.
search-tag = { $kind } ·
search-saved =
    { $count ->
       *[other] 라이브러리에 { $count }곡 있음
    }

# song page
song-eyebrow = 곡
song-view-album = 앨범 보기
song-on-album = { $album } 수록곡
song-similar = 비슷한 곡
song-waveform = 파형
song-yours = 내 활동
song-yours-plays = { $count ->
   *[other] { $count }회 재생
}
song-yours-liked = { $date }에 즐겨찾기함
song-yours-playlists = { $count ->
   *[other] 내 플레이리스트에 포함됨
}
song-show-in-folder = 폴더에서 보기
song-album-artist = 앨범 아티스트
song-streams-count = { $count ->
   *[other] 스트리밍 { $shown }회
}
song-description = 설명
song-position = 트랙 위치
song-label = 레이블
song-credits = 크레딧
song-performed-by = 아티스트
song-credits-performance = 연주 및 보컬
song-credits-writing = 작곡 및 작사
song-credits-production = 프로듀싱 및 엔지니어링
song-credits-sources = 출처
song-role-main-artist = 메인 아티스트
song-role-featured-artist = 피처링 아티스트
song-role-performer = 연주자
song-role-remixer = 리믹서
song-role-actor = 배우
song-role-conductor = 지휘자
song-role-orchestra = 오케스트라
song-role-composer = 작곡가
song-role-lyricist = 작사가
song-role-writer = 송라이터
song-role-arranger = 편곡가
song-role-producer = 프로듀서
song-role-co-producer = 공동 프로듀서
song-role-mixing-engineer = 믹싱 엔지니어
song-role-mastering-engineer = 마스터링 엔지니어
song-role-recording-engineer = 레코딩 엔지니어
song-role-engineer = 엔지니어
song-role-publisher = 퍼블리셔
song-role-assistant-engineer = 어시스턴트 엔지니어
song-role-executive-producer = 총괄 프로듀서
song-role-vocalist = 보컬
song-role-background-vocalist = 백그라운드 보컬
song-role-programmer = 프로그래밍
song-role-soloist = 솔리스트
song-role-choir = 합창단
song-role-chorus-master = 합창 지휘자
song-role-concertmaster = 악장
song-tempo = 템포
song-language = 언어
song-explicit = 성인용(Explicit)
song-local = 로컬 파일
artist-about = 아티스트 소개
artist-about-fallback = 아티스트의 인기 곡과 발매작을 둘러보세요.
artist-about-open = 아티스트로 이동
song-copyright = © { $notice }
track-row-name = { $artists }의 { $title }

# tags
tags-edit-title = 태그 편집
tags-sheet-song = 곡
tags-sheet-album = 앨범
tags-sheet-details = 상세 정보
tags-title = 제목
tags-artist = 아티스트
tags-artists = 아티스트 목록
tags-add-artist = 아티스트 추가
tags-remove-artist = 이 아티스트 제거
tags-track = 트랙 번호
tags-track-total = 총 트랙 수
tags-disc = 디스크 번호
tags-disc-total = 총 디스크 수
tags-album = 앨범
tags-album-artist = 앨범 아티스트
tags-album-artists = 앨범 아티스트 목록
tags-year = 연도
tags-genre = 장르
tags-composer = 작곡가
tags-publisher = 레이블/배급사
tags-isrc = ISRC
tags-comment = 설명
tags-keep-dates = 파일 날짜 유지

# New releases
releases-eyebrow = 팔로우하는 아티스트의 신곡
releases-checking = 아티스트 { $total }명 중 { $done }명 확인 중
releases-filters = 발매 유형
releases-filter-albums = 앨범
releases-filter-singles = 싱글 및 EP
releases-filter-compilations = 컴필레이션
releases-filter-appears-on = 참여 앨범
releases-empty = 이 기간에 팔로우하는 아티스트의 발매작이 없습니다.
releases-no-artists = 아티스트를 팔로우하면 최신 발매작을 여기에서 확인할 수 있습니다.
releases-filtered = 선택한 유형의 발매작이 없습니다.
releases-not-loaded = 최신 발매작을 불러올 수 없습니다.
releases-load-more = 더 불러오기
releases-this-week = 이번 주
releases-last-week = 지난주
releases-month = { $month ->
    [1] 1월
    [2] 2월
    [3] 3월
    [4] 4월
    [5] 5월
    [6] 6월
    [7] 7월
    [8] 8월
    [9] 9월
    [10] 10월
    [11] 11월
   *[12] 12월
}
releases-month-year = { $year }년 { releases-month }
releases-unsupported = 이 서비스는 아직 최신 발매작을 지원하지 않습니다.
releases-guest = 게스트 모드에서는 최신 발매작을 이용할 수 없습니다. 로그인된 계정이 없으면 팔로우하는 아티스트를 확인할 수 없습니다.
releases-offline = 최신 발매작을 마저 불러오려면 다시 연결하세요.
releases-incomplete = 일부 아티스트의 발매작을 불러오지 못했습니다.

statistics-title = 내 통계
statistics-periods = 기간
statistics-period-week = 주간
statistics-period-month = 월간
statistics-period-year = 연간
statistics-period-all = 전체 기간
statistics-listened-week = 이번 주 감상 시간
statistics-listened-month = 이번 달 감상 시간
statistics-listened-year = 올해 감상 시간
statistics-listened-all = 총 감상 시간
statistics-hours = { $hours }시간 { $minutes }분
statistics-minutes = { $minutes }분
statistics-more = { $period ->
    [week] 지난주
    [month] 지난달
   *[year] 작년
    } 이맘때보다 { $time } 더 들음
statistics-less = { $period ->
    [week] 지난주
    [month] 지난달
   *[year] 작년
    } 이맘때보다 { $time } 덜 들음
statistics-same = { $period ->
    [week] 지난주
    [month] 지난달
   *[year] 작년
    } 이맘때만큼 들음
statistics-plays = { $count ->
   *[other] 재생 횟수
}
statistics-songs = { $count ->
   *[other] 들은 곡 수
}
statistics-peak = 가장 많이 듣는 시간대
statistics-chart-days = 일별 감상 시간
statistics-chart-months = 월별 감상 시간
statistics-chart-hours = 시간대별 감상 시간
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = 가장 많이 재생한 아티스트
statistics-top-songs = 가장 많이 재생한 곡
statistics-top-albums = 가장 많이 재생한 앨범
statistics-empty = 아직 집계할 기록이 부족합니다.
statistics-empty-detail = 몇 곡을 감상하면 좋아하는 아티스트, 곡, 앨범이 여기에 표시됩니다.
statistics-not-loaded = 통계를 불러올 수 없습니다.
statistics-note = Tafla에서 재생한 음악을 집계합니다. 다른 기기에서 재생한 음악은 Tafla가 열려 있는 동안에만 집계됩니다.
statistics-note-since = { statistics-note } 집계 시작일: { $date }
statistics-estimated = { $date }까지의 감상 시간은 재생 기록을 바탕으로 추정한 값입니다.
statistics-earlier = 이전
statistics-later = 다음
statistics-listened = 감상 시간
statistics-listened-range = 감상 시간: { $range }
statistics-day = { $month } { $day }일 ({ $weekday })
statistics-with-year = { $year }년 { $when }
statistics-range-month = { $month } { $from }일~{ $to }일
statistics-range-months = { $first } { $from }일~{ $last } { $to }일
statistics-range-full = { $from }~{ $to }
statistics-more-before = { $period ->
    [week] 그 전주
    [month] 그 전달
   *[year] 그 전해
}보다 { $time } 더 들음
statistics-less-before = { $period ->
    [week] 그 전주
    [month] 그 전달
   *[year] 그 전해
}보다 { $time } 덜 들음
statistics-same-before = { $period ->
    [week] 그 전주
    [month] 그 전달
   *[year] 그 전해
}만큼 들음
statistics-share = { $period ->
    [week] 한 주 전체
    [month] 한 달 전체
    [year] 한 해 전체
   *[all] 전체 감상 시간
    }의 { $percent }%
statistics-back = 기간 전체로 돌아가기
statistics-back-hours = 모든 시간대로 돌아가기
statistics-day-ahead = 아직 오지 않은 날입니다.
statistics-month-ahead = 아직 오지 않은 달입니다.
statistics-quiet = 여기는 조용합니다.
statistics-quiet-day = 이날에는 재생한 음악이 없습니다.
statistics-quiet-then = 이때는 재생한 음악이 없습니다.
statistics-quiet-hour = 이 시간대에는 재생한 음악이 없습니다.
statistics-quiet-yet = 아직 재생한 음악이 없습니다. 음악을 재생하면 여기에 표시됩니다.
statistics-open-history = 재생 기록을 엽니다.
statistics-show-songs = 전체 곡 순위를 표시합니다.
statistics-open-day = 해당 날짜를 표시합니다.
statistics-order = 정렬 기준
statistics-order-plays = 재생 수
statistics-order-time = 시간
statistics-long-artists = 가장 오래 들은 아티스트
statistics-long-songs = 가장 오래 들은 곡
statistics-long-albums = 가장 오래 들은 앨범
statistics-show-all = 모두 보기 ({ $count })
statistics-play-top = 상위 { $count }곡 재생
statistics-save = 플레이리스트로 저장
statistics-days = { $count ->
   *[other] { $count }일
}
statistics-streak = 연속 감상 중, 최고 기록은 { $longest }
statistics-streak-record = 연속 감상 중, 최고 기록입니다!
statistics-streak-longest = 최장 연속 감상 기록
statistics-busiest = 가장 많이 들은 날: { $time }
statistics-newcomers = { $count ->
   *[other] 처음 들은 아티스트
}
song-fans = 팬
song-fans-boards = 팬 순위표
song-fans-top = 최다 재생
song-fans-first = 초기 최다 재생
song-fans-top-caption = 가장 많이 재생함
song-fans-first-caption = 발매 후 첫 { $days ->
   *[other] { $days }일
    } 동안 가장 많이 재생함
song-fan-plays = { $count ->
   *[other] { $shown }회 재생
}

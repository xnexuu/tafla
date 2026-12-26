# track menu
menu-new-playlist = 새 플레이리스트
menu-remove-copies-from-playlist = { $count ->
   *[other] 플레이리스트에서 중복 포함 { $count }개 모두 제거
}
menu-new-folder = 새 폴더
menu-import-playlist = 플레이리스트 가져오기…
menu-playlist-from-folder = 폴더에서 플레이리스트 만들기…
menu-no-playlists = 플레이리스트 없음
menu-search-playlists = 플레이리스트 검색
menu-search-folders = 폴더 검색
menu-save-library = 라이브러리
menu-add-to-library = 즐겨찾기에 추가
menu-remove-from-library = 즐겨찾기에서 제거
menu-side-like = { $name } 즐겨찾기에 추가
menu-side-unlike = { $name } 즐겨찾기에서 제거
menu-remove-tracks-from-playlist = { $count ->
   *[other] 플레이리스트에서 { $count }트랙 제거
}
menu-remove-tracks-from-history = { $count ->
   *[other] 재생 기록에서 { $count }트랙 제거
}
menu-download = 다운로드
menu-remove-download = 다운로드 항목 제거
menu-downloading = 다운로드 중입니다. 중지하려면 클릭
menu-start-radio = 라디오 시작
menu-repost = 재게시
menu-unrepost = 재게시 취소
menu-follow-person = 이 사용자 팔로우
menu-unfollow-person = 이 사용자 팔로우 취소
menu-follow-checking = 팔로우 여부 확인 중…
menu-go-to-album = 앨범으로 이동
menu-go-to-artist = 아티스트로 이동
menu-go-to-playlist = 플레이리스트로 이동
menu-go-to-folder = 폴더로 이동
menu-move-to-folder = 폴더로 이동
menu-folder-top = 폴더 없음
menu-view-details = 상세 정보 보기
menu-open-in-apple-music = Apple Music에서 열기
menu-copy-link = 링크 복사
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = sono.rs를 통해 모든 서비스에서 열기
menu-copy-local-path = 로컬 경로
menu-select-all = 전체 선택
menu-remove-from-queue = 재생 목록에서 제거
menu-export-playlist = 플레이리스트 내보내기…
menu-add-playlist-to-library = 라이브러리에 추가
menu-remove-playlist-from-library = 라이브러리에서 제거
menu-make-playlist-public = 공개로 전환
menu-make-playlist-private = 비공개로 전환
menu-play-artist = 아티스트 재생
menu-play-album = 앨범 재생
menu-play-playlist = 플레이리스트 재생
menu-play-from = 재생 출처
menu-find-copy = 다른 서비스에서 찾기
menu-play-station = 방송국 재생

# playlist editor
menu-copy-link-none = 공유할 링크가 없습니다.
menu-copy-link-local = 로컬 아티스트와 플레이리스트에는 링크가 없습니다.
menu-play-next = { $count ->
    [1] 바로 다음에 재생
   *[other] { $count }트랙을 바로 다음에 재생
}
menu-add-to-queue = { $count ->
    [1] 재생 목록에 추가
   *[other] 재생 목록에 { $count }트랙 추가
}
menu-play-last = { $count ->
    [1] 맨 마지막에 재생
   *[other] { $count }트랙을 맨 마지막에 재생
}
menu-delete-track-files = { $count ->
    [1] 트랙 파일 삭제
   *[other] 트랙 파일 { $count }개 삭제
}
menu-add-to-playlist = { $count ->
    [1] 플레이리스트에 추가
   *[other] 플레이리스트에 { $count }트랙 추가
}

# smart rules
smart-rules-create-title = 새 스마트 플레이리스트
smart-rules-edit-title = 스마트 규칙
smart-rules-loading = 서버에서 규칙을 불러오는 중…
smart-rules-saving = 저장 중…
smart-rules-failed-title = 규칙을 읽을 수 없습니다.
smart-rules-match-all = 모두 일치
smart-rules-match-any = 하나라도 일치
smart-rules-match-toggle = 다음 규칙 중 모두 일치할지 하나라도 일치할지 선택
smart-rules-of-following = (다음 조건)
smart-rules-add-condition = 조건 추가
smart-rules-add-group = 그룹 추가
smart-rules-remove-group = 이 그룹 제거
smart-rules-remove-condition = 이 규칙 제거
smart-rules-empty-group = 아직 규칙이 없습니다.
smart-rules-field = 필드
smart-rules-custom-field = 사용자 지정 필드
smart-rules-custom-field-pick = 사용자 지정 필드…
smart-rules-custom-field-placeholder = 태그 이름
smart-rules-operator = 연산자
smart-rules-value-placeholder = 값
smart-rules-range-and = ~
smart-rules-true = 예
smart-rules-false = 아니요
smart-rules-unknown-note = 서버에서 보낸 그대로 유지됨
smart-rules-synced-title = 파일에서 동기화되는 플레이리스트입니다.
smart-rules-synced-message = 다음 스캔 시 여기에서 수정한 내용이 덮어쓰일 수 있습니다.
smart-rules-sort-label = 정렬 기준
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = 정렬 방향 없음
smart-rules-order-asc = 오름차순
smart-rules-order-desc = 내림차순
smart-rules-order-toggle = 정렬 방향
smart-rules-limit-label = 개수 제한
smart-rules-limit-placeholder = 일치하는 모든 항목
smart-rules-problem-empty-group = 그룹에 규칙이 없습니다.
smart-rules-problem-missing-field = 조건에 필드가 지정되지 않았습니다.
smart-rules-problem-range = 범위에는 최솟값과 최댓값이 모두 필요합니다.
smart-rules-problem-days = 일수에는 숫자를 입력해야 합니다.
smart-rules-problem-playlist = 플레이리스트 규칙에는 플레이리스트를 선택해야 합니다.
smart-rules-problem-truth = 이 규칙에는 참/거짓 값이 필요합니다.
smart-rules-problem-compared = 입력한 값이 규칙에 맞지 않습니다.
smart-rules-problem-boolean = 불리언 필드에는 참/거짓 값이 필요합니다.
smart-rules-problem-bad-order = 정렬 순서는 asc 또는 desc여야 합니다.

# playlist editor
playlist-name-placeholder = 플레이리스트 이름
playlist-create-title = 플레이리스트 만들기
playlist-create-shelf = 저장 위치
playlist-edit-title = 플레이리스트 편집
playlist-cover-choose = 사진 선택
playlist-cover-remove = 커버 제거
playlist-cover-unopenable = Tafla에서 이 파일을 열 수 없습니다.
playlist-cover-too-large = 이 사진은 40 MB보다 큽니다.
playlist-cover-not-a-picture = JPEG, PNG 또는 WebP 이미지 파일이 아닙니다.

# cover viewer
playlist-delete-title = 플레이리스트 삭제
folder-name-placeholder = 폴더 이름
folder-create-title = 폴더 만들기
folder-rename-title = 폴더 이름 바꾸기
folder-delete-title = 폴더 삭제
folder-delete-confirm = “{ $name }” 폴더를 삭제하시겠습니까? 폴더 안의 플레이리스트는 라이브러리에 그대로 유지됩니다.
playlist-again-title = 다시 추가하시겠습니까?
playlist-again-confirm = 이 트랙은 이미 “{ $name }”에 있습니다. 중복해서 추가하시겠습니까?
playlist-again-add = 다시 추가

# station editor
station-create = 새 방송국
station-create-title = 새 라디오 방송국
station-edit-title = 라디오 방송국 편집
station-delete-title = 라디오 방송국 제거
station-name = 이름
station-name-placeholder = 방송국 이름
station-name-missing = 방송국 이름을 입력하세요.
station-address = 스트림 주소
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = http:// 또는 https://로 시작하는 주소를 입력하세요.
station-homepage = 웹사이트
station-homepage-placeholder = 선택 사항
station-cover = 로고
station-cover-placeholder = 이미지 주소 (선택 사항)
station-cover-choose = 사진 선택
station-play = 재생
station-website = 웹사이트 열기
station-copy-address = 스트림 주소 복사
station-edit = 편집
station-remove = 제거
stations-import = 방송국 가져오기
stations-export = 방송국 내보내기
menu-import-stations = 방송국 가져오기…
menu-export-stations = 방송국 내보내기…

# confirm

# cover viewer
cover-view = 커버 보기
cover-zoom-in = 확대
cover-zoom-out = 축소
cover-zoom-fit = 창에 맞추기
cover-copy-address = 이미지 주소 복사

# confirm
confirm-delete-track-files-title = 트랙 파일을 삭제하시겠습니까?
confirm-delete-track-files = { $count ->
    [1] 파일이 디스크에서 영구적으로 삭제됩니다. 이 작업은 되돌릴 수 없습니다.
   *[other] 파일 { $count }개가 디스크에서 영구적으로 삭제됩니다. 이 작업은 되돌릴 수 없습니다.
}
confirm-uninstall-widevine-title = Widevine 모듈을 제거하시겠습니까?
confirm-uninstall-widevine = Tafla가 Google에서 다운로드한 복사본을 삭제합니다. 다시 다운로드할 때까지 { -protected-tracks }을 재생할 수 없습니다.
confirm-remove-soloist-title = Soloist를 제거하시겠습니까?
confirm-remove-soloist = Tafla가 Soloist 프로그램, API 키 및 로그인 정보를 삭제합니다. Spotify는 다시 내장 플레이어를 사용하게 됩니다.
confirm-remove-downloads-title = 모든 다운로드 항목을 제거하시겠습니까?
confirm-remove-downloads = 모든 서비스에서 다운로드한 모든 곡이 이 컴퓨터에서 삭제됩니다. 다시 다운로드하기 전까지는 스트리밍으로 재생됩니다.
confirm-delete-named = “{ $name }”을(를) 삭제하시겠습니까? 이 작업은 되돌릴 수 없습니다.
confirm-delete-comment-title = 이 댓글을 삭제하시겠습니까?
confirm-delete-comment = 모든 사용자에게 이 댓글이 더 이상 표시되지 않으며, 이 작업은 되돌릴 수 없습니다.
confirm-open-website-title = 웹사이트를 여시겠습니까?
confirm-open-website = 브라우저에서 { $url }을(를) 엽니다.
confirm-continue = 계속
confirm-leave-playlist-title = 이 플레이리스트에서 나가시겠습니까?
confirm-leave-playlist = “{ $name }”에 더 이상 참여하지 않게 됩니다. 다시 초대받아야만 돌아올 수 있습니다.
confirm-remove-copies-title = 모든 복사본을 제거하시겠습니까?
confirm-remove-copies = { $count ->
    [1] 선택한 항목만이 아니라 복사본 { $count }개가 플레이리스트에서 제거됩니다.
   *[other] 선택한 항목만이 아니라, 선택한 곡의 복사본 { $count }개가 모두 플레이리스트에서 제거됩니다.
}
confirm-remove-copies-all = 모두 제거
confirm-discard-theme-title = 저장하지 않은 테마를 버리시겠습니까?
confirm-discard-theme = “{ $name }”의 변경 사항이 사라집니다.

# copying a playlist to another service
menu-copy-to-service = 다른 서비스로 복사
transfer-title = 다른 서비스로 복사
transfer-choose = “{ $name }”을(를) 복사할 곳을 선택하세요. Tafla가 그곳에서 모든 곡을 찾아본 다음, 플레이리스트를 만들기 전에 결과를 먼저 보여 줍니다.
transfer-no-targets = 먼저 다른 서비스에 로그인하거나 음악 폴더를 추가하세요. Deezer로는 아직 복사할 수 없습니다.
transfer-accounts = 계정 열기
transfer-opening = 준비 중…
transfer-looking = “{ $name }”의 곡 찾는 중 ({ $service })
transfer-copying = “{ $name }”에 곡 추가 중 ({ $service })
transfer-progress = { $all }곡 중 { $done }곡
transfer-slowed = { $service }에서 잠시 멈추도록 요청하여 Tafla가 기다리는 중입니다.
transfer-all = 전체 { $count }
transfer-found = 찾음 { $count }
transfer-unsure = 불확실 { $count }
transfer-missing = 없음 { $count }
transfer-left-out = 제외 { $count }
transfer-filter = 표시할 곡
transfer-name = 새 플레이리스트 이름
transfer-review = “{ $name }”을(를) 복사하기 전에 곡을 확인하세요 ({ $service }). 기존 플레이리스트는 그대로 유지됩니다.
transfer-private = 새 플레이리스트는 비공개로 만들어집니다.
transfer-visibility = Tafla에서는 { $service } 플레이리스트의 공개 설정을 변경할 수 없습니다. 복사한 후 해당 서비스에서 확인하세요.
transfer-single = 중복된 곡은 한 번만 추가됩니다.
transfer-limit = { $service }의 플레이리스트에는 최대 { $count }곡까지 담을 수 있으므로 처음 { $count }곡만 추가됩니다.
transfer-unsure-note = { $count ->
   *[other] Tafla가 확신하지 못하는 { $count }곡은 직접 수락하지 않으면 제외됩니다.
}
transfer-accept-unsure = 불확실한 곡 모두 수락
transfer-create = { $count ->
   *[other] { $count }곡으로 플레이리스트 만들기
}
transfer-accept = 이 곡 사용
transfer-other = 다른 곡 선택
transfer-leave-out = 제외
transfer-bring-back = 다시 포함
transfer-nothing = 찾을 수 없음
transfer-unchecked = 확인하지 못함
transfer-skipped = 제외됨
transfer-doubt-title = 제목 불일치?
transfer-doubt-artist = 아티스트 불일치?
transfer-doubt-guest = 피처링 불일치?
transfer-doubt-version = 버전 불일치?
transfer-doubt-length = 길이 불일치
transfer-doubt-explicit = 성인용 여부 불일치?
transfer-picker = “{ $name }”에 맞는 곡 선택
transfer-search-placeholder = 아티스트와 제목으로 검색
transfer-search = 검색
transfer-search-empty = 검색 결과가 없습니다. 다른 검색어를 입력해 보세요.
transfer-choices = 찾은 곡
transfer-choose-this = 선택
transfer-chosen = 선택됨
transfer-back = 목록으로 돌아가기
transfer-hide = 백그라운드에서 계속
transfer-stop = 중지
transfer-continue = 계속
transfer-end = 여기서 끝내기
transfer-paused-busy = 현재 { $service }에서 요청을 더 받지 않습니다. 몇 분 후에 계속하세요.
transfer-paused-offline = { $service }에 연결할 수 없습니다. 인터넷 연결을 확인한 후 계속하세요.
transfer-paused-signed-out = { $service }에 다시 로그인해야 합니다. 설정에서 로그인한 후 계속하세요.
transfer-paused-refused = { $service }에서 마지막 요청을 거부하여 Tafla가 복사를 중지했습니다.
transfer-paused-empty = 여기에는 복사할 곡이 없습니다.
transfer-paused-stopped = 복사를 중지했습니다.
transfer-paused-interrupted = 복사가 끝나기 전에 Tafla가 종료되었습니다.
transfer-kept = “{ $name }”에 { $all }곡 중 { $done }곡이 들어 있습니다. 계속하면 나머지 곡만 중복 없이 추가됩니다.
transfer-done = { $count ->
   *[other] “{ $name }”에 { $count }곡을 복사했습니다 ({ $service }).
}
transfer-refused = { $service }에서 받지 않은 곡: { $songs }
transfer-refused-more = { $service }에서 받지 않은 곡: { $songs } 외 { $count }곡
transfer-short = { $count ->
   *[other] { $service }에 표시되는 곡이 Tafla가 추가한 것보다 { $count }곡 적습니다. 해당 서비스에서 플레이리스트를 확인하세요.
}
transfer-exposed = 플레이리스트를 비공개로 설정하지 못했습니다. { $service }에서 공개 설정을 확인하세요.
transfer-open = 플레이리스트 열기

members-title = اعضا
members-empty = برای دیدن افرادی که با شما گوش می‌دهند، نشستی شروع کنید یا به نشستی بپیوندید
members-picked = آهنگ در حال پخش در صف قرار گرفت
members-listens-on = { $name }، در { $service } گوش می‌دهد

participants-title = شرکت‌کنندگان
participants-open = نمایش شرکت‌کنندگان
participants-two = { $first } و { $second }
participants-more = { $first }، { $second } و { $others } نفر دیگر
participants-you = { $name } (شما)
participants-creator = سازنده
participants-contributor = مشارکت‌کننده
participants-viewer = می‌تواند گوش دهد
participants-added = { $count ->
    [0] آهنگی اضافه نکرده است
    [one] { $count } آهنگ
   *[other] { $count } آهنگ
}
participants-profile = باز کردن پروفایل
participants-incomplete = ممکن است کسی که چیزی اضافه نکرده است اینجا نباشد.
participants-open-in = باز کردن در { $service }
playlist-invite = کپی پیوند دعوت
playlist-leave = ترک لیست پخش

# login
login-restoring = در حال بررسی نشست ذخیره‌شدهٔ شما…
login-authorizing = در انتظار تأیید در مرورگر شما…
login-browser-confirmed = ورود کامل شد. می‌توانید به Tafla برگردید.
login-signed-in = وارد شده به‌عنوان { $name }
login-failed-title = ورود ناموفق بود
login-window-title = ورود به { $provider }
challenge-window-title = به { $provider } نشان دهید ربات نیستید
login-problem-region = Spotify ورود از کشوری را که در آن هستید نمی‌پذیرد. از کشور محل سکونت خود وارد شوید یا کشور حساب Spotify خود را تغییر دهید.
login-problem-credentials = نشست ذخیره‌شدهٔ شما برای این سرویس دیگر معتبر نیست. برای ادامه دوباره وارد شوید.
login-problem-password = سرور این نام کاربری و رمز عبور را نپذیرفت. آن‌ها را بررسی کنید و دوباره تلاش کنید.
login-problem-server = Tafla نتوانست به این سرور متصل شود. نشانی و درگاه را بررسی کنید، مطمئن شوید سرور روشن است و برای نشانی https، گواهی آن مورد اعتماد است.
login-problem-network = Tafla نتوانست به سرویس موسیقی دسترسی پیدا کند. اتصال اینترنت خود را بررسی کنید و دوباره تلاش کنید.
login-problem-blocked = سرویس موسیقی از شبکهٔ شما اتصال نمی‌پذیرد. اگر VPN استفاده می‌کنید، سرور دیگری را امتحان کنید یا آن را خاموش کنید.
login-problem-cancelled = ورود در مرورگر تأیید نشد یا زمان آن تمام شد. برای تکمیل دوباره شروع کنید.
login-problem-refused = Spotify ورود را رد کرد. کمی صبر کنید و دوباره تلاش کنید.
login-problem-window = پنجرهٔ ورود باز نشد. این پنجره به Microsoft Edge WebView2 نیاز دارد. WebView2 را از وب‌سایت Microsoft نصب یا به‌روز کنید، یا جای‌گذاری دستی کوکی‌ها را انتخاب کنید.
login-problem-premium = Tafla از طریق Spotify Premium پخش می‌کند و این حساب آن را ندارد. با یک حساب Premium وارد شوید تا ادامه دهید.
login-problem-subscription = اشتراک فعالی روی این Apple ID وجود ندارد.
login-subscription-check = بررسی Apple Music
login-sign-in = ورود با { $provider }
login-connect-cookies = جای‌گذاری دستی کوکی‌ها
login-cookie-open = باز کردن { $provider }
login-cookie-submit = ادامه
login-cookie-hint = سربرگ درخواست Cookie را اینجا جای‌گذاری کنید
login-cookie-step-1 = music.youtube.com را باز کنید و مطمئن شوید وارد شده‌اید. پنجرهٔ ناشناس بهترین گزینه است.
login-cookie-step-2 = F12 را بزنید، زبانهٔ Network را باز کنید و صفحه را دوباره بارگذاری کنید.
login-cookie-step-3 = هر درخواستی با نام «browse» یا «next» را انتخاب کنید.
login-cookie-step-4 = در بخش Headers، Cookie را زیر Request Headers پیدا کنید، روی آن راست‌کلیک کنید و مقدارش را کپی کنید.
login-cookie-step-note = حتماً کل مقدار را جای‌گذاری کنید، از جمله SAPISID و ‎__Secure-3PAPISID.
login-cookie-header-title = کوکی‌های { $provider } خود را جای‌گذاری کنید تا ورود کامل شود
login-cookie-apple-step-3 = هر درخواستی به { $site } را انتخاب کنید.
login-cookie-apple-note = حتماً کل مقدار را جای‌گذاری کنید، از جمله { $cookie }.
login-cookie-named-title = کوکی { $provider } خود را جای‌گذاری کنید تا ورود کامل شود
login-cookie-named-hint = مقدار کوکی را اینجا جای‌گذاری کنید
login-cookie-named-step-1 = { $site } را باز کنید و مطمئن شوید وارد شده‌اید.
login-cookie-named-step-2 = F12 را بزنید و زبانهٔ Storage را در Firefox یا زبانهٔ Application را در Chrome باز کنید.
login-cookie-named-step-3 = Cookies را باز کنید، { $site } را انتخاب کنید و کوکی به نام { $cookie } را پیدا کنید.
login-cookie-named-step-4 = روی مقدارش دو بار کلیک کنید و آن را کپی کنید.
login-cookie-named-note = فقط مقدار { $cookie } کافی است. سربرگ کامل Cookie که از زبانهٔ Network کپی شده هم کار می‌کند.
login-guest-title = حالت مهمان
login-guest-use = استفاده از حالت مهمان
login-device-code = این کد را در { $url } وارد کنید
login-server-title = اتصال به سرور Subsonic شما
login-server-detail = Navidrome، Gonic یا هر سرور OpenSubsonic.
login-subsonic-hint = برای Navidrome و Gonic و هر سرور OpenSubsonic دیگر.
login-server-hint = https://music.example.com
login-jellyfin-title = اتصال به Jellyfin
login-jellyfin-detail = با حساب Jellyfin خود وارد شوید.
login-quick-connect = ورود با Quick Connect
login-username-hint = نام کاربری
login-password-hint = رمز عبور
login-server-submit = ورود
login-server-edit-title = ویرایش سرور
login-password-keep = برای حفظ رمز عبور فعلی، خالی بگذارید.
login-connection-name = نام
login-connection-name-hint = سرور خانگی
login-account-title = انتخاب حساب
login-account-detail = در این نشست با بیش از یک حساب Google وارد شده‌اید. حسابی را که Tafla باید استفاده کند انتخاب کنید.
login-profile-title = انتخاب پروفایل
login-profile-detail = این حساب بیش از یک پروفایل دارد. پروفایلی را که Tafla باید استفاده کند انتخاب کنید.
login-server-pick-title = انتخاب سرور
login-server-pick-detail = این حساب Plex می‌تواند از بیش از یک سرور استفاده کند. سروری را که Tafla باید از آن پخش کند انتخاب کنید.
login-library-title = انتخاب کتابخانهٔ موسیقی
login-library-detail = این سرور بیش از یک کتابخانهٔ موسیقی دارد. کتابخانه‌ای را که Tafla باید نشان دهد انتخاب کنید.
login-choose-title = ورود به { $provider }
login-choose-detail = نحوهٔ ورود به { $provider } را انتخاب کنید.
login-providers = سرویس‌های موسیقی
login-welcome-title = به Tafla خوش آمدید
login-welcome-detail = می‌توانید بعداً در تنظیمات سرویس‌های بیشتری اضافه کنید.
login-headline = همهٔ موسیقی شما
login-spotify-detail = حساب Spotify Premium خود را متصل کنید. ورود در مرورگر شما و در صفحهٔ خود Spotify انجام می‌شود.
login-connect-spotify = اتصال به Spotify
login-other-services = سرویس‌های دیگر
login-or = یا
login-offline-title = آفلاین
login-offline-use = ادامه به‌صورت آفلاین

# album and playlist pages

# playlist folder page
folder-empty = این پوشه خالی است
folder-missing = این پوشه دیگر در کتابخانهٔ شما نیست

# artist page
artist-eyebrow = هنرمند
artist-monthly-listeners =
    { $count ->
        [one] { $value } شنوندهٔ ماهانه
       *[other] { $value } شنوندهٔ ماهانه
    }
artist-followers = { $count ->
    [one] { $value } دنبال‌کننده
   *[other] { $value } دنبال‌کننده
}
artist-popular = محبوب‌ترین‌ها
artist-popular-empty = هنوز چیزی از این هنرمند برای پخش نیست
artist-favorite-songs = آهنگ‌های محبوب شما
artist-favorite-songs-count =
    { $count ->
        [one] { $count } آهنگ در علاقه‌مندی‌های شما
       *[other] { $count } آهنگ در علاقه‌مندی‌های شما
    }
artist-releases = انتشارها
release-countdown-heading = شمارش معکوس انتشار
release-countdown-left =
    تا { $days ->
        [one] { $days } روز
       *[other] { $days } روز
    }، { $hours ->
        [one] { $hours } ساعت
       *[other] { $hours } ساعت
    }، { $minutes ->
        [one] { $minutes } دقیقه
       *[other] { $minutes } دقیقه
    } و { $seconds ->
        [one] { $seconds } ثانیه
       *[other] { $seconds } ثانیه
    } دیگر منتشر می‌شود
release-countdown-days = { $count ->
        [one] روز
       *[other] روز
    }
release-countdown-hours = { $count ->
        [one] ساعت
       *[other] ساعت
    }
release-countdown-minutes = { $count ->
        [one] دقیقه
       *[other] دقیقه
    }
release-countdown-seconds = { $count ->
        [one] ثانیه
       *[other] ثانیه
    }
artist-filter-all = همه
artist-filter-singles = تک‌آهنگ‌ها
artist-filter-eps = ئی‌پی‌ها
artist-playlists = لیست‌های پخش
artist-appears-on = حضور در
album-also-like = شاید این‌ها را هم بپسندید
album-more-by = آثار دیگر ⁨{ $artist }⁩
album-similar-artists = هنرمندان مشابه
album-label = ℗ ⁨{ $label }⁩
album-disc = دیسک { $number }
album-disc-work = دیسک { $number } · { $work }
album-other-tracks = آهنگ‌های دیگر

# user profile page
user-eyebrow = پروفایل
user-followers = { $count ->
    [one] { $value } دنبال‌کننده
   *[other] { $value } دنبال‌کننده
}
user-following = { $count ->
   *[other] { $value } دنبال‌شونده
}
user-follow = دنبال کردن
user-followed = دنبال می‌کنید
user-unfollow = لغو دنبال کردن
user-playlists = لیست‌های پخش عمومی
user-playlists-empty = هنوز لیست پخش عمومی وجود ندارد

# home page
home-greeting-morning = صبح بخیر
home-greeting-afternoon = روز بخیر
home-greeting-evening = شب بخیر
home-quick-picks = انتخاب‌های سریع
home-quick-picks-empty = چند آهنگ را پسند کنید تا اینجا نمایش داده شوند
home-recently-added = اخیراً اضافه‌شده
home-newest-releases = تازه‌ترین انتشارها
home-recently-played = اخیراً پخش‌شده
home-suggested = آهنگ‌هایی برای کشف
home-most-played = پرپخش‌ترین‌ها
home-favorite-albums = آلبوم‌های محبوب
home-artists = هنرمندان
home-collection-albums = آلبوم‌های مجموعهٔ شما

# powerbar (quick search)
powerbar-title = جست‌وجوی سریع
powerbar-open = باز کردن
powerbar-queue = افزودن به صف پخش
powerbar-song = رفتن به آهنگ
powerbar-mine = در کتابخانهٔ شما
powerbar-others = در { $name }

# search page
search-placeholder = چه می‌خواهید گوش دهید؟
search-browse = مرور
search-submit = جست‌وجو
search-open-link = باز کردن پیوند در Tafla
search-recent = جست‌وجوهای اخیر
search-forget = حذف از تاریخچه
genre-empty = هنوز چیزی اینجا نیست
genre-featured = ویژه
search-best-match = بهترین نتیجه
search-no-matches = نتیجه‌ای نیست
search-results = نتایج
search-artists = هنرمندان
search-albums-playlists = آلبوم‌ها و لیست‌های پخش
search-songs-stations = آهنگ‌ها و ایستگاه‌های رادیویی
search-services = سرویس‌های این نتایج
search-also-on = در { $name } هم هست
search-plays-from = از { $name } پخش می‌شود
search-services-all = همه
search-service-count = { $name } · { $count }
search-service-asking = در حال جستجو در { $name }…
search-service-waiting = جستجو هنوز ادامه دارد…
search-service-found = { $name }: { $count ->
    [0] چیزی پیدا نشد
    [one] { $count } نتیجه
   *[other] { $count } نتیجه
}
search-service-lost = در حال حاضر دسترسی به { $name } ممکن نیست. برای تلاش دوباره کلیک کنید
search-service-checked = { $name } می‌خواهد مطمئن شود که انسان هستید. برای انجام بررسی کلیک کنید
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } آهنگ در کتابخانه
       *[other] { $count } آهنگ در کتابخانه
    }

# song page
song-eyebrow = آهنگ
song-view-album = مشاهدهٔ آلبوم
song-on-album = در آلبوم ⁨{ $album }⁩
song-similar = آهنگ‌های مشابه
song-waveform = شکل موج
song-yours = مال شما
song-yours-plays = { $count ->
    [one] { $count } بار پخشش کرده‌اید
   *[other] { $count } بار پخشش کرده‌اید
}
song-yours-liked = در { $date } پسندیده‌اید
song-yours-playlists = { $count ->
    [one] در لیست پخش شما
   *[other] در لیست‌های پخش شما
}
song-show-in-folder = نمایش در پوشه
song-album-artist = هنرمند آلبوم
song-streams-count = { $count ->
    [one] { $shown } پخش
   *[other] { $shown } پخش
}
song-description = توضیحات
song-position = جایگاه
song-label = ناشر
song-credits = عوامل
song-performed-by = اجرا توسط
song-credits-performance = اجرا‌کنندگان
song-credits-writing = آهنگسازی و متن ترانه
song-credits-production = تهیه‌کنندگی و مهندسی صدا
song-credits-sources = منابع
song-role-main-artist = هنرمند اصلی
song-role-featured-artist = هنرمند مهمان
song-role-performer = اجرا‌کننده
song-role-remixer = ریمیکس‌کننده
song-role-actor = بازیگر
song-role-conductor = رهبر ارکستر
song-role-orchestra = ارکستر
song-role-composer = آهنگساز
song-role-lyricist = ترانه‌سرا
song-role-writer = نویسنده
song-role-arranger = تنظیم‌کننده
song-role-producer = تهیه‌کننده
song-role-co-producer = تهیه‌کنندهٔ مشترک
song-role-mixing-engineer = مهندس میکس
song-role-mastering-engineer = مهندس مسترینگ
song-role-recording-engineer = مهندس ضبط
song-role-engineer = مهندس
song-role-publisher = ناشر
song-role-assistant-engineer = دستیار مهندس
song-role-executive-producer = تهیه‌کنندهٔ اجرایی
song-role-vocalist = آواز
song-role-background-vocalist = آواز پس‌زمینه
song-role-programmer = برنامه‌نویسی
song-role-soloist = تک‌نواز
song-role-choir = گروه کر
song-role-chorus-master = رهبر گروه کر
song-role-concertmaster = کنسرت‌مایستر
song-tempo = تمپو
song-language = زبان
song-explicit = صریح
song-local = فایل محلی
artist-about = دربارهٔ هنرمند
artist-about-fallback = آهنگ‌های محبوب و آثار این هنرمند را بشناسید.
artist-about-open = رفتن به هنرمند
song-copyright = © { $notice }
track-row-name = { $title } از { $artists }

# tags
tags-edit-title = ویرایش برچسب‌ها
tags-sheet-song = آهنگ
tags-sheet-album = آلبوم
tags-sheet-details = جزئیات
tags-title = عنوان
tags-artist = هنرمند
tags-artists = هنرمندان
tags-add-artist = افزودن هنرمند
tags-remove-artist = حذف این هنرمند
tags-track = شمارهٔ قطعه
tags-track-total = تعداد قطعه‌های انتشار
tags-disc = شمارهٔ دیسک
tags-disc-total = تعداد دیسک‌های انتشار
tags-album = آلبوم
tags-album-artist = هنرمند آلبوم
tags-album-artists = هنرمندان آلبوم
tags-year = سال
tags-genre = ژانر
tags-composer = آهنگساز
tags-publisher = ناشر
tags-isrc = ISRC
tags-comment = نظر
tags-keep-dates = حفظ تاریخ فایل

# New releases
releases-eyebrow = از هنرمندانی که دنبال می‌کنید
releases-checking = در حال بررسی { $done } از { $total } هنرمند
releases-filters = نوع انتشار
releases-filter-albums = آلبوم‌ها
releases-filter-singles = تک‌آهنگ‌ها و ئی‌پی‌ها
releases-filter-compilations = مجموعه‌ها
releases-filter-appears-on = حضور در
releases-empty = در این بازه انتشاری از هنرمندانی که دنبال می‌کنید نیست.
releases-no-artists = هنرمندان را دنبال کنید تا انتشارهای تازه‌شان را اینجا ببینید.
releases-filtered = انتشاری از این نوع‌ها نیست.
releases-not-loaded = انتشارهای تازه بارگذاری نشدند.
releases-load-more = بارگذاری بیشتر
releases-this-week = این هفته
releases-last-week = هفتهٔ گذشته
releases-month = { $month ->
    [1] ژانویه
    [2] فوریه
    [3] مارس
    [4] آوریل
    [5] مه
    [6] ژوئن
    [7] ژوئیه
    [8] اوت
    [9] سپتامبر
    [10] اکتبر
    [11] نوامبر
   *[12] دسامبر
}
releases-month-year = { releases-month } { $year }
releases-unsupported = این سرویس هنوز از انتشارهای تازه پشتیبانی نمی‌کند.
releases-guest = انتشارهای تازه در حالت مهمان در دسترس نیست. بدون ورود به حساب، Tafla نمی‌داند کدام هنرمندان را دنبال می‌کنید.
releases-offline = برای کامل شدن بارگذاری انتشارهای تازه، دوباره وصل شوید.
releases-incomplete = انتشارهای بعضی هنرمندان بارگذاری نشد.
statistics-title = آمار شما
statistics-periods = بازهٔ زمانی
statistics-period-week = هفته
statistics-period-month = ماه
statistics-period-year = سال
statistics-period-all = از ابتدا
statistics-listened-week = زمان گوش دادن در این هفته
statistics-listened-month = زمان گوش دادن در این ماه
statistics-listened-year = زمان گوش دادن در این سال
statistics-listened-all = کل زمان گوش دادن
statistics-hours = { $hours } ساعت و { $minutes } دقیقه
statistics-minutes = { $minutes } دقیقه
statistics-more = { $time } بیشتر از همین موقع در { $period ->
    [week] هفتهٔ گذشته
    [month] ماه گذشته
   *[year] سال گذشته
}
statistics-less = { $time } کمتر از همین موقع در { $period ->
    [week] هفتهٔ گذشته
    [month] ماه گذشته
   *[year] سال گذشته
}
statistics-same = به‌اندازهٔ همین موقع در { $period ->
    [week] هفتهٔ گذشته
    [month] ماه گذشته
   *[year] سال گذشته
}
statistics-plays = { $count ->
    [one] پخش
   *[other] پخش
}
statistics-songs = { $count ->
    [one] آهنگ متفاوت
   *[other] آهنگ متفاوت
}
statistics-peak = بیشتر در این ساعت گوش می‌دهید
statistics-chart-days = زمان گوش دادن، روز به روز
statistics-chart-months = زمان گوش دادن، ماه به ماه
statistics-chart-hours = زمان گوش دادن بر اساس ساعت روز
statistics-bar = { $when }: { $time }، { $plays }
statistics-top-artists = پرپخش‌ترین هنرمندان
statistics-top-songs = پرپخش‌ترین آهنگ‌ها
statistics-top-albums = پرپخش‌ترین آلبوم‌ها
statistics-empty = هنوز برای آمار گرفتن زود است
statistics-empty-detail = چند آهنگ گوش کنید تا هنرمندان، آهنگ‌ها و آلبوم‌های محبوبتان اینجا نمایش داده شوند.
statistics-not-loaded = آمار بارگذاری نشد.
statistics-note = این آمار آنچه را در Tafla پخش می‌کنید می‌شمارد. پخش روی دستگاه‌های دیگر فقط وقتی شمرده می‌شود که Tafla باز باشد.
statistics-note-since = { statistics-note } شمارش از { $date } شروع شده است.
statistics-estimated = زمان گوش دادن تا { $date } بر اساس تاریخچهٔ پخش شما تخمین زده شده است.
statistics-earlier = قبل‌تر
statistics-later = بعدتر
statistics-listened = زمان گوش دادن
statistics-listened-range = زمان گوش دادن: { $range }
statistics-day = { $weekday }، { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from } تا { $to } { $month }
statistics-range-months = { $from } { $first } تا { $to } { $last }
statistics-range-full = { $from } تا { $to }
statistics-more-before = { $time } بیشتر از { $period ->
    [week] هفتهٔ
    [month] ماه
   *[year] سال
} قبل
statistics-less-before = { $time } کمتر از { $period ->
    [week] هفتهٔ
    [month] ماه
   *[year] سال
} قبل
statistics-same-before = به‌اندازهٔ { $period ->
    [week] هفتهٔ
    [month] ماه
   *[year] سال
} قبل
statistics-share = ٪{ $percent } از { $period ->
    [week] کل هفته
    [month] کل ماه
    [year] کل سال
   *[all] کل زمان گوش دادن شما
}
statistics-back = بازگشت به کل بازه
statistics-back-hours = بازگشت به همهٔ ساعت‌ها
statistics-day-ahead = این روز هنوز نرسیده است
statistics-month-ahead = این ماه هنوز نرسیده است
statistics-quiet = اینجا خبری نیست
statistics-quiet-day = آن روز چیزی پخش نشد.
statistics-quiet-then = آن موقع چیزی پخش نشد.
statistics-quiet-hour = در این ساعت چیزی پخش نشد.
statistics-quiet-yet = هنوز چیزی پخش نشده است. چیزی پخش کنید تا اینجا نمایش داده شود.
statistics-open-history = تاریخچهٔ گوش دادن شما را باز می‌کند
statistics-show-songs = رتبه‌بندی کامل آهنگ‌ها را نشان می‌دهد
statistics-open-day = آن روز را نشان می‌دهد
statistics-order = ترتیب
statistics-order-plays = تعداد پخش
statistics-order-time = زمان
statistics-long-artists = هنرمندانی که بیشترین زمان را با آن‌ها گذرانده‌اید
statistics-long-songs = آهنگ‌هایی که بیشترین زمان را با آن‌ها گذرانده‌اید
statistics-long-albums = آلبوم‌هایی که بیشترین زمان را با آن‌ها گذرانده‌اید
statistics-show-all = نمایش همه ({ $count })
statistics-play-top = پخش { $count } مورد برتر
statistics-save = ذخیره به‌عنوان لیست پخش
statistics-days = { $count ->
    [one] { $count } روز
   *[other] { $count } روز
}
statistics-streak = پیاپی با موسیقی، رکورد شما { $longest } است
statistics-streak-record = پیاپی با موسیقی، این رکورد شماست!
statistics-streak-longest = پیاپی، طولانی‌ترین دورهٔ شما با موسیقی است
statistics-busiest = روزی که بیشتر از همه گوش دادید: { $time }
statistics-newcomers = { $count ->
    [one] هنرمندی که برای اولین بار شنیدید
   *[other] هنرمندی که برای اولین بار شنیدید
}
song-fans = طرفداران
song-fans-boards = تابلوی طرفداران
song-fans-top = برترین‌ها
song-fans-first = اولین‌ها
song-fans-top-caption = آن را بیشتر از همه پخش کرده‌اند
song-fans-first-caption = بیشترین پخش در { $days ->
    [one] روز اول
   *[other] { $days } روز اول
}
song-fan-plays = { $count ->
    [one] { $shown } پخش
   *[other] { $shown } پخش
}

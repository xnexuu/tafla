# queue panel
queue-title = Fronta
queue-history = Historie
queue-now-playing = Teď se hraje
playing-open-lyrics = Otevřít text
lyrics-centre = Text uprostřed
lyrics-centre-leave = Zpět na obal
friends-title = Aktivita přátel
friends-now = Teď
friends-row = { $name }: { $title }, { $artists }
friends-own-row = Ty, { $name }: { $title }, { $artists }
friends-you = Ty
friends-loading = Zjišťuje se, co přátelé poslouchají…
friends-empty = Nikdo z tvých přátel teď není aktivní
friends-empty-detail = Lidé, které sleduješ, se tu objeví, jakmile začnou sdílet, co poslouchají.
friends-failed = Aktivitu přátel se nepodařilo načíst
friends-failed-detail = Tvoje hudební služba ji nabízí neoficiálně, takže nemusí fungovat pokaždé.
queue-from = Z
queue-from-radio = Rádio { $name }
queue-next-in-queue = Další ve frontě
queue-up-next = Následuje
queue-reset = Obnovit
queue-clear = Vymazat
queue-save = Uložit jako playlist
player-add-to-playlist = Přidat do playlistu
queue-added-by = Přidáno uživatelem { $name }
queue-empty = Tvoje fronta je prázdná
queue-similar = Podobné skladby
queue-radio = Přehrávat podobné skladby automaticky
queue-recommended = Doporučeno chytrým náhodným přehráváním
queue-return-playing = Zpět k tomu, co se hraje
queue-peek-next = Další
queue-peek-open = Otevřít frontu

# player bar
player-nothing-playing = Nic se nehraje
player-shuffle = Náhodně
player-shuffle-on = Náhodné přehrávání zapnuto
player-shuffle-smart = Chytré náhodné přehrávání
player-repeat = Opakovat
player-repeat-all = Opakovat vše
player-repeat-one = Opakovat jednu
player-mute = Ztlumit
player-unmute = Zapnout zvuk
player-previous = Předchozí skladba
player-next = Další skladba
player-previous-station = Předchozí stanice
player-next-station = Další stanice
player-fullscreen = Teď se hraje
player-fullscreen-leave = Zavřít Teď se hraje
player-time-left = -{ $time }
player-time-left-spoken = Zbývá { $time }
devices-this-computer = Tento počítač
devices-connecting = Připojuje se…
player-away = Hraje na { $device }
player-away-connecting = Připojuje se k { $device }
player-away-here = Přehrávat tady
devices-jam-join = Připojit se k Jamu…
devices-jam-join-title = Připojit se k Jamu
devices-jam-join-detail = Vlož odkaz, který ti poslal kamarád
devices-jam-link-hint = Odkaz na Jam
devices-jam-start = Spustit Jam
devices-jam-copy = Kopírovat odkaz na Jam
devices-jam-code-menu = Zobrazit QR kód
devices-jam-code-title = Naskenuj a připoj se k Jamu uživatele { $host }
devices-jam-code-title-anonymous = Naskenuj a připoj se k Jamu
devices-jam-code-close = Zavřít
devices-jam-leave = Opustit Jam
devices-jam-end = Ukončit Jam
devices-jam-host = Hostitel
devices-jam-you = Ty
devices-jam-remove = Odebrat
devices-jam-people = { $count ->
    [one] V tomto Jamu je { $count } člověk
    [few] V tomto Jamu jsou { $count } lidé
    [many] V tomto Jamu je { $count } člověka
   *[other] V tomto Jamu je { $count } lidí
    }
devices-jam-remove-member = Odebrat { $name }
devices-jam-invite-title = Připojit se k Jamu uživatele { $host }?
devices-jam-invite-title-anonymous = Připojit se k tomuto Jamu?
devices-jam-invite-detail = { $count ->
    [one] V tomto Jamu už je { $count } člověk.
    [few] V tomto Jamu už jsou { $count } lidé.
   *[other] V tomto Jamu už je { $count } lidí.
}
devices-jam-invite-join = Připojit se
player-sessions = Relace
devices-spotify-jams = Jamy Spotify
devices-session-start = Spustit Relaci
devices-session-join = Připojit se k Relaci…
devices-session-join-title = Připojit se k Relaci
devices-session-join-detail = Zadej kód, který ti poslal kamarád
devices-session-join-confirm = Připojit se
player-session-looking = Hledá se { $name } ve tvé službě
player-session-held = Čeká se, až v Relaci skončí { $name }
devices-session-code = Kód Relace
devices-session-code-menu = Zobrazit kód Relace
devices-session-code-title = Tvůj kód Relace
devices-session-code-detail = Připojit se s tímto kódem může kdokoli přihlášený k { $provider }
devices-session-code-detail-any = Připojit se s tímto kódem může kdokoli, ať používá kteroukoli službu
devices-session-code-close = Hotovo
devices-session-copy = Kopírovat kód
devices-session-leave = Opustit Relaci
devices-session-end = Ukončit Relaci
devices-session-reconnecting = Znovu se připojuje…
devices-session-people = { $count ->
    [one] V této Relaci je { $count } člověk
    [few] V této Relaci jsou { $count } lidé
    [many] V této Relaci je { $count } člověka
   *[other] V této Relaci je { $count } lidí
    }
fullscreen-artwork = Obal
fullscreen-lyrics-beside = Obal a text
fullscreen-panels = Zobrazení Teď se hraje

# play button
play-pause = Pozastavit
play-stop = Zastavit
play-resume = Pokračovat
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Jiný kodek

comments-title = Komentáře
comments-nothing = Pusť něco a přečti si, co o tom píšou posluchači
comments-unsupported = Služba této skladby nemá komentáře
comments-failed = Komentáře se nepodařilo načíst
comments-empty = Tuto skladbu zatím nikdo neokomentoval
comments-closed = Komentáře jsou u této skladby vypnuté
comments-loading = Načítají se další komentáře…
comments-row = { $name }: { $text }
comments-row-at = { $name }, { $time }: { $text }
comments-play-from = Přehrát od { $time }
comments-reply = Odpovědět
comments-delete = Smazat
comments-artist = Interpret
comments-liked-by = Líbí se uživateli { $name }
comments-replies = { $count ->
    [one] { $count } odpověď
    [few] { $count } odpovědi
   *[other] { $count } odpovědí
}
comments-replies-hide = Skrýt odpovědi
comments-replies-more = Další odpovědi
comments-read-more = Číst dál
comments-loading-replies = Načítají se odpovědi…
comments-like = Líbí se mi
comments-unlike = Už se mi nelíbí
comments-likes = { $count ->
    [one] { $count } lajk
    [few] { $count } lajky
   *[other] { $count } lajků
}
comments-count = { $count ->
    [one] { $count } komentář
    [few] { $count } komentáře
   *[other] { $count } komentářů
}
comments-reposts = { $count ->
    [one] { $count } sdílení
    [few] { $count } sdílení
   *[other] { $count } sdílení
}
comments-repost = Sdílet se sledujícími
comments-unrepost = Zrušit sdílení
comments-count-thousands = { $value } tis.
comments-count-millions = { $value } mil.
comments-write-hint = Napiš komentář
comments-reply-hint = Napiš odpověď
comments-replying = Odpověď pro: { $name }
comments-reply-cancel = Zrušit odpověď
comments-send = Odeslat
comments-post-failed = Komentář se nepodařilo přidat
comments-age-minutes = { $count ->
    [one] Před minutou
   *[other] Před { $count } minutami
}
comments-age-hours = { $count ->
    [one] Před hodinou
   *[other] Před { $count } hodinami
}
comments-age-days = { $count ->
    [one] Před jedním dnem
   *[other] Před { $count } dny
}
comments-age-weeks = { $count ->
    [one] Před týdnem
   *[other] Před { $count } týdny
}
comments-age-months = { $count ->
    [one] Před měsícem
   *[other] Před { $count } měsíci
}
comments-age-years = { $count ->
    [one] Před rokem
   *[other] Před { $count } lety
}

# lyrics
lyrics-title = Text písně
lyrics-idle = Spusť přehrávání a text se tu objeví
lyrics-loading = Hledá se text písně…
lyrics-missing = Text se nepodařilo najít, promiň!
lyrics-instrumental = Tato skladba je instrumentální
lyrics-failed = Služba s texty písní je nedostupná
lyrics-follow = Vrátit se k aktuálnímu řádku
lyrics-copy = Kopírovat text
lyrics-source = Text ze zdroje { $source }
lyrics-source-local = Text z místního souboru
lyrics-writers = Napsali { $writers }
lyrics-submitter = Přidáno uživatelem { $name }
lyrics-instrumental-break = Instrumentální mezihra
lyrics-translate = Překlad textu
lyrics-pack-fetching = Stahuje se { $language }…
lyrics-pack-fetching-size = Stahuje se { $language }, { $size } MB…
lyrics-pack-failed = Nepodařilo se stáhnout: { $language }
lyrics-pack-no-room = Na disku není dost místa: { $language }
lyrics-pack-stop = Zastavit stahování
lyrics-translating = Překládá se…
lyrics-translating-stop = Zastavit a překládat na tomto počítači
lyrics-translate-again = Přeložit znovu
lyrics-large-wrong-key = OpenRouter klíč nepřijímá, a tak překládá tento počítač
lyrics-large-no-credits = Kredit u OpenRouter došel, a tak překládá tento počítač
lyrics-large-limit = Limit u OpenRouter je vyčerpaný, a tak zatím překládá tento počítač
lyrics-large-busy = Model je zaneprázdněný, a tak překládá tento počítač
lyrics-large-slow = Model odpovídal příliš dlouho, a tak překládá tento počítač
lyrics-large-offline = OpenRouter není dostupný, a tak překládá tento počítač
lyrics-large-refused = Model tento text odmítl, a tak překládá tento počítač
lyrics-large-privacy = Nastavení soukromí u OpenRouter tento model vylučuje, a tak překládá tento počítač
lyrics-large-muddled = Odpověď modelu nedávala smysl, a tak překládá tento počítač
lyrics-large-gone = Vybraný model už neexistuje, a tak překládá tento počítač. Vyberte jiný v nastavení.
likers-one = Líbí se uživateli { $first }
likers-two = Líbí se uživatelům { $first } a { $second }
likers-more = Líbí se uživatelům { $first }, { $second } a { $others ->
    [one] jednomu dalšímu člověku, kterého sleduješ
    [few] { $others } dalším lidem, které sleduješ
   *[other] { $others } dalším lidem, které sleduješ
}

mini-player-title = Minipřehrávač Tafly
mini-player-new = Otevřít minipřehrávač
mini-player-main = Zobrazit hlavní okno

output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }

player-apple-title = Ovládání Apple Music
player-apple-waiting = Čeká se na přehrávání. Spusť ho v Apple Music.
player-apple-connected = Připojeno
player-apple-unavailable = Windows neodpovídá. Zkouší se to znovu…
player-apple-disconnect = Skrýt ovládání Apple Music

phone-connected = Připojeno
phone-connecting = Připojuje se…
phone-lost = Spojení ztraceno
phone-retry = Zkusit znovu
phone-unpaired = Tento telefon není spárovaný
phone-unpaired-detail = Naskenuj kód v nastavení Tafly na počítači.
phone-nothing = Nic se nehraje
phone-play = Přehrát
phone-pause = Pozastavit
phone-next = Další
phone-previous = Předchozí
phone-volume = Hlasitost
phone-position = Pozice
phone-queue = Fronta
phone-queue-empty = Fronta je prázdná
phone-queue-more = a ještě { $count }
phone-busy = Je připojeno příliš mnoho telefonů
phone-outdated = Načti tuto stránku znovu
phone-live = Živě
phone-now-playing = Teď se hraje
phone-library = Knihovna
phone-back = Zpět
phone-play-all = Přehrát
phone-shuffle = Náhodně
phone-loading = Načítá se…
phone-failed = Toto se nepodařilo načíst
phone-library-empty = Zatím žádné playlisty
phone-list-empty = Nejsou tu žádné skladby
phone-remote-title = Ovládání z telefonu
phone-remote-about = Otevře v prohlížeči telefonu stránku, kde vidíš, co hraje, a můžeš vybírat skladby. Funguje přes tvoji vlastní síť. Na veřejné Wi-Fi to nech vypnuté, protože spojení není šifrované.
phone-remote-turn-on = Zapnout
phone-remote-settings = Nastavení ovládání

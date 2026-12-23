<img src="assets/brand/tafla.png" alt="" width="88">

# Tafla

[English](README.md) · **Polski**

Nieoficjalny odtwarzacz muzyki na Windows, napisany w Ruście. Układ znany z aplikacji na komputer, wygląd z przezroczystego szkła i tło w kolorach okładki tego, co akurat gra.

**[Pobierz Tafla-Setup.exe](https://github.com/xnexuu/tafla/releases/latest)**

## Co potrafi

- biblioteka, playlisty, polubione utwory i wyszukiwarka z twojego konta
- dwa style: szklane **Panele** i **Kapsuła** z pływającym odtwarzaczem, w wersji ciemnej i jasnej
- tło w kolorach okładki albo jedna z sześciu stałych palet
- playlisty z wyszukiwarką, informacją, kto dodał utwór, listą uczestników i filtrem powtórek
- statystyki słuchania, liczone i trzymane tylko na twoim komputerze
- przenoszenie muzyki między urządzeniami i wspólne słuchanie w Jamie
- tekst piosenki w panelu albo na środku ekranu, z podświetlaniem słów
- korektor z 10 suwakami, gotowymi brzmieniami i własnymi profilami
- jakość bezstratna przez Soloist, odtwarzacz od Spotify
- status na Discordzie, mini odtwarzacz i automatyczne aktualizacje

## Instalacja

1. Pobierz **Tafla-Setup.exe** z [najnowszego wydania](https://github.com/xnexuu/tafla/releases/latest) i uruchom go.
2. Windows może ostrzec przed nieznanym wydawcą, bo aplikacja nie ma płatnego podpisu. Sprawdź, czy plik pochodzi z tego repozytorium, a potem kliknij **Więcej informacji → Uruchom mimo to**.
3. Kliknij **Połącz ze Spotify** i zaloguj się w przeglądarce, na stronie Spotify.

Potrzebujesz Windows 10 lub 11 i konta **Spotify Premium**.

## Gdy muzyka nie chce grać

Na części kont Spotify wymaga swojego odtwarzacza, Soloist. Tafla sama o nim powie, a ustawiasz go raz:

1. **Pobierz**: program przychodzi prosto ze Spotify.
2. **Otwórz stronę Spotify**, zaloguj się na to samo konto, zaakceptuj warunki i utwórz klucz (API key).
3. **Wklej klucz**: Tafla dokończy resztę.

Klucz działa jak hasło, więc nikomu go nie pokazuj. Jeśli łączenie utknie, wyłącz na chwilę VPN.

Przy Soloist korektor nie działa na muzykę ze Spotify, tylko na pliki z komputera. Na Windows wizualizator rysuje falę, która podąża za głośnością muzyki, a na macOS i Linuksie jest wtedy ukryty.

## Podwójny status na Discordzie

Jeśli masz Spotify podłączone do Discorda, pokaże on dwa statusy: „Słucha Spotify” i „Słucha Tafla”. Pierwszy wyłączysz w Discordzie, w **Ustawienia użytkownika → Połączenia → Spotify**. Drugi wyłączysz w Tafli, w **Ustawienia → Integracje → Discord**.

## Czego nie ma

Teledysków, AI DJ-a i podcastów. Aktywność znajomych jest eksperymentalna i może nie działać. Planem i płatnościami zarządzasz na stronie Spotify.

## Kompilacja

Potrzebne są [Rust](https://rustup.rs) i Visual Studio Build Tools z narzędziami C++.

```powershell
cargo run --locked --release --package sonora
```

## Pochodzenie i licencja

Tafla jest przeróbką projektu [Sonora](https://github.com/sonorahq/sonora) i korzysta z pracy jego autorów. [Oryginalny opis Sonory](docs/SONORA-README.md) został zachowany. Kod jest udostępniony na licencji [GPL-3.0](COPYING), tak jak oryginał.

Tafla nie jest powiązana ze Spotify ani z autorami Sonory i nie jest przez nich wspierana. Nie służy do kopiowania muzyki ani omijania zabezpieczeń.

# Tafla

Nieoficjalny odtwarzacz muzyki na Windows, napisany w Ruście. Układ znany z aplikacji na komputer, wygląd z przezroczystego szkła i tło w kolorach okładki tego, co akurat gra.

> **Projekt w budowie.** W tym repozytorium jest na razie kod Sonory, na której opiera się Tafla. Nowy wygląd pojawi się tu, gdy będzie działał.

## Co powstaje

- trzy szklane panele: biblioteka, lista utworów i „teraz gra”
- tło w kolorach okładki, wersja ciemna i jasna oraz stałe palety do wyboru
- strona główna, fragment tekstu i informacje o wykonawcy
- aktywność znajomych

## Wymagania

- Windows 10 lub 11
- konto Spotify Premium, jeśli chcesz słuchać muzyki ze Spotify

## Kompilacja

Potrzebne są [Rust](https://rustup.rs) i Visual Studio Build Tools z narzędziami C++.

```powershell
cargo run --locked --release --package sonora
```

## Pochodzenie i licencja

Tafla jest przeróbką projektu [Sonora](https://github.com/sonorahq/sonora) i korzysta z pracy jego autorów. [Oryginalny opis Sonory](docs/SONORA-README.md) został zachowany. Kod jest udostępniony na licencji [GPL-3.0](COPYING), tak jak oryginał.

Tafla nie jest powiązana ze Spotify ani z autorami Sonory i nie jest przez nich wspierana. Nie służy do kopiowania muzyki ani omijania zabezpieczeń.

---

*Tafla is an unofficial, work-in-progress fork of [Sonora](https://github.com/sonorahq/sonora), a native music client written in Rust, licensed under GPL-3.0. It is not affiliated with Spotify or the Sonora project.*

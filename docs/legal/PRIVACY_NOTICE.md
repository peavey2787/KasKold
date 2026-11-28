# Privacy notice

Effective 27 November 2026.

KasKold is open-source, non-custodial software. KasKold runs no application server:
nothing holds your keys, your recovery phrase, your passphrase or your wallet
balance, and there is no account to create. The apps carry no advertising,
analytics or telemetry code, and KasKold charges no fees.

## The signing device

The KasKold hardware firmware has no network stack. It exchanges data only through
QR codes you scan or display and microSD cards you insert. Your secrets stay on the
device, encrypted when you choose to save them there, or on media you create.

## KasKold Vault (web, Android and iOS)

The Vault apps never reach the network for wallet data. The Android app declares no
internet permission, so the operating system gives it no way to reach a network.
The iOS app contains no networking code. The web app's content security policy
allows it to load and connect only to the site that served it, which serves static
files and nothing else. Vault data stays on your device, and any backup you export
goes where you put it.

## KasKold Companion (web, Android and iOS)

The Companion is a watch-only wallet. It never holds your private keys, but it has
to reach the network to show balances and broadcast transactions. It stores its
settings, labels and watch-only data locally in your browser or app, and they
are never sent to KasKold.

Each service below sees your IP address and the request itself, as any web server
does. Each operator applies its own privacy terms. Setting your own node or REST
server in the Companion's settings replaces the public ones.

| Service | Operator | When it is used | What it receives |
| --- | --- | --- | --- |
| Public Kaspa nodes (`*.kaspa.stream`, `*.kaspa.red`, `*.kaspa.green`, `*.kaspa.blue`), or a node you choose | Community operators | Whenever the Companion is connected | Your wallet addresses, and transactions you broadcast |
| `api.kaspa.org` (`api-tn10`, `api-tn12` on testnets), or a REST server you choose | Kaspa ecosystem operators | Balances, history, used-address detection, covenant recovery, and the in-browser stealth payment scan | Your wallet addresses and covenant addresses; the stealth scan asks for recent block ranges, not your addresses |
| `api.kasplex.org`, `krc721.stream` | Token indexer operators | Viewing KRC-20 and KRC-721 assets | Your wallet addresses |
| `api.coingecko.com`, with `api.coinpaprika.com` as a fallback | CoinGecko, Coinpaprika | Showing prices and portfolio charts | The asset and currency requested, not your addresses |
| `api.open-meteo.com`, `geocoding-api.open-meteo.com` | Open-Meteo | Only when you use the weather cover in the Android or iOS app | The city you search for and the coordinates of the city you pick; the app does not read your device location |
| `explorer.kaspa.org`, `kaspa.stream` | Explorer operators | Only when you open a transaction or address link | The transaction or address in the link |

Anyone watching the public Kaspa network can see the addresses and amounts of every
transaction. That is a property of the network, not of this software.

## kaskold.com

`kaskold.com` is a static landing page. `vault.kaskold.com` and
`companion.kaskold.com` serve the Vault and Companion web apps as static files.
All three are hosted by Hostinger. They set no cookies and load no analytics or
tracking scripts. The apps run entirely in your browser once loaded, and what you
do in them is not sent back to these sites.

Like any web server, Hostinger's servers record each request: your IP address and
the country it maps to, the time, the file requested, the response status and your
browser's user-agent string. These access logs rotate and are kept for up to 30
days, then deleted. They are used only to operate and secure the sites, and are
not shared or sold.

You can avoid these sites entirely by building the apps from source, or by using
a release you have downloaded and verified.

## Contact

KasKold has no email or support desk. Ask privacy questions in
[GitHub issues](https://github.com/peavey2787/KasKold/issues). Report security
problems privately as described in [SECURITY.md](../../SECURITY.md).

## Changes

Changes to this notice are made in this file, so its history is public in the
repository.

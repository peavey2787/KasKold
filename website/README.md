# kaskold.com websites

KasKold publishes three static sites. None runs server code, sets cookies or
loads analytics.

| Host | Serves |
| --- | --- |
| `kaskold.com` | The landing page in [`kaskold.com/`](kaskold.com/). It links to both apps, states the Secure Boot exception and links the privacy notice. |
| `vault.kaskold.com` | The KasKold Vault Web signer, built from `apps/kaskold-vault-web`. |
| `companion.kaskold.com` | The watch-only KasKold Companion Web app, built from `apps/kaskold-companion-web`. |

Each app has its own origin, so the browser keeps Vault's storage apart from
Companion's.

KasKold runs no other server: no indexer, prover or relay. Companion scans for
stealth payments in the browser through the public Kaspa REST API.

## Build

```bash
make website
```

This builds the Vault and Companion release runtimes and stages the landing page.
Each site ends up under `target/website/<host>/` with:

- a `.htaccess` generated from [`hosting/htaccess.in`](hosting/htaccess.in). It
  forces HTTPS, adds HSTS, forbids framing, serves `.wasm` correctly and allows
  the camera only on the two apps, which scan QR codes;
- a `SHA256SUMS` manifest of every served file;
- an upload bundle, `target/website/<host>.zip`. Bundles hold fixed timestamps
  and modes, so the same sources give the same bytes.

To rebuild only the landing page, run `python website/assemble.py --site kaskold.com`.

## Deploy to Hostinger

Deployment is manual and nothing in this repository uploads anything.

1. Build from the commit you are releasing, with a clean working tree.
2. In hPanel, add the subdomains `vault` and `companion` to `kaskold.com` if they
   do not exist yet. Note the folder hPanel creates for each.
3. For each host, empty its folder, then upload its zip with the File Manager and
   extract it there. Hidden files must be kept, because `.htaccess` carries the
   security headers.
4. Make sure SSL is active on all three hosts.
5. Check each live host:

   ```bash
   curl -sI https://kaskold.com/
   ```

   The response must include `strict-transport-security`, `x-frame-options: DENY`
   and `permissions-policy`, and must not set a cookie. Open each app once and
   check the browser console for errors.

## Access logs

The [privacy notice](../docs/legal/PRIVACY_NOTICE.md) promises that access logs
rotate and are kept for at most 30 days. Hostinger keeps website access logs for
7 days, then deletes them, which is within that promise. Do not download or keep
copies of these logs, and do not enable any analytics or tracking service on
these hosts. If the hosting changes, keep log retention at 30 days or less, or
update the privacy notice first.

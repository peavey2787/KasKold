#!/usr/bin/env python3
"""Generate the short user-facing KasKold PDF guides from repository facts.

The detailed Markdown documentation remains authoritative. These PDFs are
compact printable operator guides and deliberately avoid release claims that
require physical-device evidence.
"""
from __future__ import annotations

from pathlib import Path
import sys

DOCS_BUILD_DIR = Path(__file__).resolve().parent
if str(DOCS_BUILD_DIR) not in sys.path:
    sys.path.insert(0, str(DOCS_BUILD_DIR))
from guide_layout import (  # noqa: E402
    GUIDES,
    MARGIN_X,
    PAGE_W,
    build,
    bullet,
    callout,
    data_table,
    p,
    section,
)


def companion_guide() -> None:
    usable = PAGE_W - 2 * MARGIN_X
    story: list[object] = [
        callout(
            "KasKold Companion is strictly watch-only on Web, Android, and iOS. "
            "Wallet creation, recovery phrases, private keys, and signing belong only to KasKold Hardware or KasKold Vault."
        ),
        *section(1, "Start with kpub management", [
            p("Companion opens on the public-account surface. Load or select a kpub exported by Hardware or Vault. Broadcast TX and Multisig remain available directly from startup."),
            data_table(
                ["Companion can", "Companion cannot"],
                [
                    ["Manage kpubs, addresses, balances, UTXOs and history", "Create or restore a private wallet"],
                    ["Construct ordinary, multisig, covenant and stealth transactions", "Store a mnemonic, seed, xprv or private key"],
                    ["Prepare signing requests and accept signed responses", "Sign locally"],
                    ["Finalize and broadcast", "Unlock a software signer"],
                ],
                [0.5 * usable, 0.5 * usable],
            )
        ]),
        *section(2, "Prepare and authorize a spend", [
            bullet("Enter destination, amount, fee policy, and optional UTXO controls in Companion."),
            bullet("Companion prepares the PSKT/KSPT signing request from public/watch-only state."),
            bullet("Transfer the request to KasKold Hardware or Vault Web/Android/iOS."),
            bullet("Review recipient, amount, fee, change, network, and relevant covenant/multisig context on the signer, then approve there."),
            bullet("Return the signed response to Companion for finalization and broadcast."),
        ]),
        *section(3, "Signer choices", [
            data_table(
                ["Signer", "Role"],
                [
                    ["KasKold Hardware", "Purpose-built offline CoreS3 signer"],
                    ["KasKold Vault Web", "Browser software signer without blockchain watcher/node/broadcast capability"],
                    ["KasKold Vault Android / iOS", "Dedicated network-isolated native signer apps"],
                ],
                [0.35 * usable, 0.65 * usable],
            )
        ]),
        *section(4, "Node, privacy, and safety", [
            bullet("A public Kaspa node can observe queried addresses and can misrepresent network state. Use a trusted/private node when that trade-off matters."),
            bullet("Treat Companion as potentially hostile for authorization purposes: the Hardware/Vault review is the authority for a spend."),
            bullet("Companion never becomes a signer by changing a mode; there is no software-custody mode in Companion."),
        ]),
    ]
    build(
        "Companion_User_Guide.pdf",
        "KasKold Companion User Guide",
        "Watch-only kpub management, transaction preparation, external signing, finalization, and broadcast",
        story,
    )

def quick_start() -> None:
    usable = PAGE_W - 2 * MARGIN_X
    story: list[object] = [
        callout(
            "KasKold is security-critical self-custody software. Keep tested recovery backups and authorize spends on the signer, not on Companion."
        ),
        *section(1, "Choose the application", [
            data_table(
                ["Application", "Role"],
                [
                    ["KasKold Hardware", "Create/restore/review/sign on purpose-built CoreS3 hardware"],
                    ["Vault Web", "Create/restore/review/sign in a browser signer with no blockchain watcher"],
                    ["Vault Android / iOS", "Create/restore/review/sign in dedicated native signer apps"],
                    ["Companion Web / Android / iOS", "Watch-only kpub management, network state, transaction construction and broadcast"],
                ],
                [0.36 * usable, 0.64 * usable],
            )
        ]),
        *section(2, "Create or restore", [
            bullet("Create or restore the wallet only in KasKold Hardware or a Vault app."),
            bullet("Back up the BIP39 mnemonic plus optional passphrase before relying on the wallet."),
            bullet("Export only the public kpub to Companion."),
        ]),
        *section(3, "Use Companion", [
            bullet("Load/manage the kpub on Companion startup."),
            bullet("Use watch-only tools for balances, history, Broadcast TX, Multisig, and transaction construction."),
            bullet("When a signature is needed, transfer the signing request to Hardware/Vault and return the signed response."),
        ]),
        *section(4, "Verify releases and qualification", [
            p("Use <b>make release</b> for the reproducible normal-release build and manifest verification. Secure Boot provisioning is separate and explicit. CoreS3 Lite remains qualification-pending until physical HIL evidence is recorded."),
        ]),
    ]
    build(
        "KasKold_Quick_Start_Guide.pdf",
        "KasKold Quick Start Guide",
        "Hardware and Vault custody, watch-only Companion, recovery, signing, and release verification",
        story,
    )

def security_architecture() -> None:
    usable = PAGE_W - 2 * MARGIN_X
    story: list[object] = [
        callout(
            "Assurance is layered, not absolute: automated QA and reproducible builds do not make consumer hardware tamper resistant or formally verified."
        ),
        *section(1, "Trust and custody boundaries", [
            data_table(
                ["Component", "Security role"],
                [
                    ["KasKold Hardware", "Offline key custody, independent parsing/review/signing, QR/SD exchange"],
                    ["KasKold Vault Web", "Software custody/review/signing; no blockchain watcher/node/broadcast path"],
                    ["KasKold Vault Android / iOS", "Dedicated network-isolated software signer applications"],
                    ["KasKold Companion Web / Android / iOS", "Strictly watch-only online state, transaction construction, finalization and broadcast"],
                ],
                [0.31 * usable, 0.69 * usable],
            )
        ]),
        *section(2, "Secret boundary", [
            bullet("Companion does not depend on hot-wallet, vault-runtime, or offline-signer and cannot create/restore/sign wallets."),
            bullet("Vault applications reuse the shared Rust vault-runtime and hardened signing implementation; UI layers do not reimplement cryptography."),
            bullet("Ordinary signer operations use constrained Rust state and do not expose private-key bytes as a side effect of signing."),
        ]),
        *section(3, "Entropy and key lifecycle", [
            p("Hardware seed creation uses the documented checked hardware entropy pipeline. Vault software wallet creation uses the platform CSPRNG through Rust. Transient buffers are zeroized where the implementation owns them."),
        ]),
        *section(4, "Transaction and QR authorization", [
            bullet("KSPT v4 multi-frame assembly is session-bound and rejects conflicting/mixed framing."),
            bullet("Hardware and Vault parse and review signing intent independently of Companion."),
            bullet("Vault scanning enters review state; signing requires a separate explicit approval action."),
        ]),
        *section(5, "Compatibility identifiers and residual risks", [
            p("Some legacy wire and cryptographic domain identifiers intentionally retain historical KasSigner spelling because renaming them would alter compatibility or cryptographic semantics."),
            bullet("Residual risks include physical/fault attacks, compromised online clients/nodes/toolchains, weak backups/passwords, and unqualified hardware variants."),
        ]),
    ]
    build(
        "KasKold_Security_Architecture.pdf",
        "KasKold Security Architecture",
        "Hardware and Vault custody boundaries, watch-only Companion, key lifecycle, and authorization",
        story,
    )

def user_guide() -> None:
    usable = PAGE_W - 2 * MARGIN_X
    story: list[object] = [
        callout(
            "Authorization rule: Companion is watch-only. Wallet creation/restoration and transaction signing occur only in KasKold Hardware or KasKold Vault."
        ),
        *section(1, "Product family", [
            data_table(
                ["Application", "Purpose"],
                [
                    ["KasKold Hardware", "Purpose-built create/restore/review/sign device"],
                    ["KasKold Vault Web", "Browser create/restore/review/sign application without blockchain watcher"],
                    ["KasKold Vault Android / iOS", "Dedicated native create/restore/review/sign applications"],
                    ["KasKold Companion Web / Android / iOS", "Watch-only kpub/network/transaction/broadcast applications"],
                ],
                [0.38 * usable, 0.62 * usable],
            )
        ]),
        *section(2, "Wallet lifecycle and recovery", [
            bullet("Create or restore supported wallet sources only in Hardware/Vault."),
            bullet("Use mnemonic + optional passphrase as the durable cross-device recovery path."),
            bullet("Export the public kpub to Companion; never import a mnemonic/private key into Companion."),
        ]),
        *section(3, "Companion workflow", [
            bullet("Start with kpub management; Broadcast TX and Multisig remain directly available."),
            bullet("Use Companion for online observation, transaction construction, signing-request transport, finalization, and broadcast."),
            bullet("There is no Companion hot-wallet or local-signing mode."),
        ]),
        *section(4, "Hardware and Vault signing", [
            bullet("Scan/import the complete signing request and independently verify recipient, amount, fee, change, network and advanced context."),
            bullet("Approve only on the signer. Return the signed response to Companion."),
            bullet("Vault Web/Android/iOS and Hardware share the hardened Rust signing/protocol implementation rather than reimplementing cryptography in UI code."),
        ]),
        *section(5, "Hardware and qualification", [
            data_table(
                ["Target", "Support"],
                [
                    ["M5Stack CoreS3", "Hardware-qualified"],
                    ["M5Stack CoreS3 Lite", "Shared CoreS3 adapter/profile; build-supported; qualification pending"],
                ],
                [0.35 * usable, 0.65 * usable],
            )
        ]),
        *section(6, "Security habits", [
            bullet("Keep multiple tested recovery backups and start with small amounts after workflow changes."),
            bullet("Use a trusted/private node when address-query privacy matters."),
            bullet("Treat CoreS3 Lite as qualification-pending until physical HIL evidence exists."),
        ]),
    ]
    build(
        "KasKold_User_Guide.pdf",
        "KasKold User Guide",
        "Hardware, Vault, watch-only Companion, backup/recovery, signing, and maintenance",
        story,
    )

def covenants_guide() -> None:
    usable = PAGE_W - 2 * MARGIN_X
    story: list[object] = [
        callout(
            "Protocol compatibility note: some cryptographic domain strings intentionally retain their historical KasSigner spelling. "
            "They are wire/cryptographic compatibility identifiers, not product branding."
        ),
        *section(1, "Authorization boundary", [
            p("Companion constructs recognized covenant and stealth workflows online. External signing authority remains offline in KasKold Hardware or Vault; the signer independently validates supported structure and presents spend context. Opaque commitments receive stronger warnings."),
        ]),
        *section(2, "Current workflow families", [
            data_table(
                ["Family", "Purpose / boundary"],
                [
                    ["Piggy Bank / Time-Locked Savings", "Constrained savings and time/DAA release paths"],
                    ["Dead Man's Switch / Allowance / Spending Limit", "Recovery and bounded-spend policies"],
                    ["Merkle Whitelist", "Destination-restricted spending"],
                    ["Direct Channel / PayJoin / Commit-Reveal", "Structured cooperative transaction workflows"],
                    ["Private Swap v2", "Transaction-sighash-bound adaptor signatures with isolated swap keys"],
                    ["KIP-20 Vaults", "Vault/recovery policy"],
                    ["Oracle-v1", "Canonical release statement commitment with isolated oracle covenant authority"],
                    ["ZK Crowdfunding", "Proof-bound campaign workflow"],
                    ["Stealth payments", "One-time destination derivation and scanning"],
                ],
                [0.31 * usable, 0.69 * usable],
            )
        ]),
        *section(3, "COVENANT SIGN", [
            p("COVENANT SIGN authorizes an exact reviewed external commitment with an isolated mnemonic-derived covenant key. Recognized schemes are recomputed on-device where applicable. It is not a generic ordinary-wallet SIGN HASH API."),
        ]),
        *section(4, "Private Swap", [
            p("Private Swap uses isolated swap keys and transaction-sighash-bound adaptor signatures. The signer reviews the canonical claim transaction. The current path is intentionally separated from retired raw-hash/adaptor APIs."),
        ]),
        *section(5, "Oracle-v1 compatibility", [
            p('Oracle-v1 release statements use the historical cryptographic prefix "KasSigner Oracle v1 " for compatibility. KasKold preserves that domain string while the user-facing product name is KasKold.'),
        ]),
        *section(6, "Stealth", [
            p("Stealth workflows separate discovery/view capability from spend authority. Companion scans and discovers in the browser; KasKold runs no indexer or other server. Spending still follows the selected signer custody mode."),
        ]),
        *section(7, "Review checklist", [
            bullet("Confirm network, wallet identity, recipient outputs, amount, fee, and change."),
            bullet("For multisig/covenants, verify descriptor/script ownership and timing/recovery conditions."),
            bullet("Reject unknown or opaque commitment requests unless you independently understand exactly what is being authorized."),
        ]),
    ]
    build(
        "KasKold_Companion_Covenants_Stealth_Guide.pdf",
        "KasKold Companion Covenants & Stealth Guide",
        "Covenant, swap, oracle, crowdfunding, and stealth authorization workflows",
        story,
    )


def main() -> int:
    GUIDES.mkdir(parents=True, exist_ok=True)
    for generator in (companion_guide, covenants_guide, quick_start, security_architecture, user_guide):
        generator()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

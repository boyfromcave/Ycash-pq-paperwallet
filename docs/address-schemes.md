# Which post-quantum address to choose

Ycash has three post-quantum signature schemes. This paper wallet makes two of them, FN-DSA-512
(Falcon) and SLH-DSA-SHA2-128s. The third, Bonsai, is made by wallets that stay online, and
this page says why.

| | FN-DSA-512 (Falcon) | SLH-DSA-SHA2-128s | Bonsai (ZPQ-B2SB-160) |
|---|---|---|---|
| Scheme number | 2 | 1 | 3 |
| Family | lattice-based (NTRU lattices) | hash-based (SHA-2) | hash-based (BLAKE2) |
| Standard | NIST FN-DSA (FIPS 206) | NIST FIPS 205 | ZIP 274 (draft) |
| Mainnet / testnet / regtest | `sqf…` / `tqf…` / `rqf…` | `sqs…` / `tqs…` / `rqs…` | `sqb…` / `tqb…` / `rqb…` |
| Public key | 897 bytes | 32 bytes | 40 bytes |
| Signature | 666 bytes | 7,856 bytes | 7,812 bytes |
| Signing | fast on a computer; the signer uses floating-point arithmetic | slow, especially on a small device | made for small devices: a hardware wallet signs in seconds |
| Signatures per key | no limit | 2^64 (the FIPS 205 budget) | 2^21 = 2,097,152 (regular mode), 2^28 = 268,435,456 (custody mode) |
| On this paper wallet | yes | yes | no |
| Best for | everyday use | long-term cold storage | a live wallet, such as hardware-wallet signing |

A spend carries the public key and the signature, so the fee follows their size: a Falcon spend
is the smallest by far. Receiving costs nothing in any scheme; only signing (spending) uses a key.

## Falcon and SLH-DSA: keys that can live on paper

Neither scheme has a practical limit on how often a key signs. A Falcon key does not wear with
use, and an SLH-DSA key is specified for up to 2^64 signatures, far more than any wallet makes.
So the key needs nothing beyond its seed: the seed on the sheet is the whole key, it can be
imported into a wallet at any time, and nothing has to be remembered about earlier use.

- **Falcon** for everyday use: small spends, low fees, fast signing.
- **SLH-DSA** for long-term cold storage: a final NIST standard whose security rests on hash
  functions alone, the most conservative assumption; a cold key signs rarely, so its slower
  signing and larger spends matter little.

## Bonsai: a key with a signature budget

A Bonsai key makes a fixed number of signatures, set by its mode: 2,097,152 in the regular mode,
268,435,456 in the custody mode. In exchange it signs quickly on very small devices. To stay
within the budget, the wallet keeps a signature count for each key and writes the new count to
disk **before** it makes each signature. A key restored from its seed starts from the signatures
found on the chain plus a margin of 1,024.

A sheet of paper cannot carry that count. And if the same printed seed is imported into two
wallets, each wallet keeps its own count and sees only its own signatures. That is why a Bonsai
key belongs in one wallet that holds it in one place, such as the `ycashd` wallet or YEW and
`yewd`, and why this paper wallet does not print Bonsai keys.

Bonsai addresses hold plain YEC only. They are usable on the fast test network; mainnet has no
Bonsai height.

## Sources

- Falcon and SLH-DSA sizes: `ycashd` `doc/pool-operators-pq-payouts.md`, "Size and fees".
- Bonsai key, sizes, modes, counter and restore: `ycashd` `doc/pq-bonsai.md`.
- Bonsai availability: `ycashd` `doc/release-notes/release-notes-6.25.0-beta7.md`.

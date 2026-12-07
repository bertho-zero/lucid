;; The program of Natives.luc, written by hand in Clarity: each primitive called directly.
(define-constant ERR_OK (err u100))

(define-read-only (digests (b (buff 64)))
  { a: (sha256 b), b: (hash160 b), c: (keccak256 b), d: (sha512 b), e: (sha512/256 b) })

(define-read-only (digest-uint (n uint))
  (sha256 n))

(define-read-only (digest-int (i int))
  (sha256 i))

(define-read-only (double-sha (b (buff 64)))
  (sha256 (sha256 b)))

(define-read-only (from-bytes (b (buff 16)))
  { le: (buff-to-uint-le b), be: (buff-to-uint-be b), ile: (buff-to-int-le b), ibe: (buff-to-int-be b) })

(define-read-only (signed (n uint))
  (to-int n))

(define-read-only (unsigned (i int))
  (to-uint i))

(define-read-only (digits (n uint) (i int))
  { a: (int-to-ascii n), b: (int-to-ascii i), c: (int-to-utf8 n), d: (int-to-utf8 i) })

(define-read-only (text-of-bool (f bool))
  (to-ascii? f))

(define-read-only (text-of-principal (p principal))
  (to-ascii? p))

(define-read-only (text-of-bytes (b (buff 8)))
  (to-ascii? b))

(define-read-only (text-of-utf8 (u (string-utf8 8)))
  (to-ascii? u))

(define-read-only (parsed (s (string-ascii 12)) (u (string-utf8 12)))
  { a: (string-to-int? s), b: (string-to-uint? s), c: (string-to-int? u), d: (string-to-uint? u) })

(define-read-only (root (n uint))
  (sqrti n))

(define-read-only (root-int (i int))
  (sqrti i))

(define-read-only (logarithm (n uint))
  (log2 n))

(define-read-only (logarithm-int (i int))
  (log2 i))

(define-read-only (standard (p principal))
  (is-standard p))

(define-read-only (parts (p principal))
  (principal-destruct? p))

(define-private (outcome (n uint))
  (if (> n u9) (err n) (ok n)))

(define-private (refusal (n uint))
  (begin
    (print { refused: n })
    (err n)))

(define-read-only (value-of (n uint))
  (match (outcome n) value (some value) error none))

(define-read-only (error-of (n uint))
  (match (outcome n) value none error (some error)))

(define-read-only (value-or (n uint) (d uint))
  (match (outcome n) value value error d))

(define-read-only (error-or (n uint) (d uint))
  (match (outcome n) value d error error))

(define-read-only (error-forced (n uint))
  (unwrap-err-panic (outcome n)))

(define-read-only (error-or-exit (n uint))
  (let ((e (unwrap-err! (outcome n) ERR_OK)))
    (ok (+ e u1))))

;; unwrap-err! would evaluate (refusal n) even on err: the exit value waits behind asserts!.
(define-public (error-or-refusal (n uint))
  (let ((result (outcome n)))
    (asserts! (is-err result) (refusal n))
    (let ((e (unwrap-err-panic result)))
      (print { error: e })
      (ok e))))

(define-data-var flags uint u0)

(define-read-only (bits (a uint) (b uint) (c uint))
  { conj: (bit-and a b c), disj: (bit-or a b c), excl: (xor a b), excls: (bit-xor a b c), inverse: (bit-not a) })

(define-read-only (shifts (a uint) (n uint))
  { left: (bit-shift-left a n), right: (bit-shift-right a n) })

(define-read-only (signed-bits (i int) (n uint))
  { inverse: (bit-not i), left: (bit-shift-left i n), right: (bit-shift-right i n), masked: (bit-or (bit-and i -16) 3) })

(define-read-only (power (a uint) (n uint))
  (pow a n))

(define-read-only (power-int (i int) (n int))
  (pow i n))

(define-read-only (tower (a uint))
  (+ (pow a (pow u2 u3)) (pow (pow a u2) u3)))

(define-public (mix (m uint))
  (begin
    (var-set flags (bit-or (var-get flags) m))
    (var-set flags (bit-and (var-get flags) (bit-or m u240)))
    (var-set flags (xor (var-get flags) u1))
    (var-set flags (bit-shift-left (var-get flags) u2))
    (var-set flags (bit-shift-right (var-get flags) u1))
    (ok (var-get flags))))

(define-private (traced (tag uint) (v uint))
  (begin
    (print tag)
    v))

(define-public (chained (a uint) (b uint) (c uint))
  (ok (bit-or (traced u1 a) (traced u2 b) (traced u3 c))))

(define-read-only (k1-verify (digest (buff 32)) (sig (buff 65)) (key (buff 33)))
  (secp256k1-verify digest sig key))

(define-read-only (k1-recover (digest (buff 32)) (sig (buff 65)))
  (secp256k1-recover? digest sig))

(define-read-only (k1-decompress (key (buff 33)))
  (secp256k1-decompress? key))

(define-read-only (r1-verify (digest (buff 32)) (sig (buff 64)) (key (buff 33)))
  (secp256r1-verify digest sig key))

(define-read-only (ed-verify (message (buff 64)) (sig (buff 64)) (key (buff 32)))
  (ed25519-verify message sig key))

(define-read-only (output (raw (buff 2048)) (vout uint))
  (get-bitcoin-tx-output? raw vout))

(define-read-only (proven (leaf (buff 32)) (merkle-root (buff 32)) (index uint) (count uint) (siblings (list 24 (buff 32))))
  (verify-merkle-proof leaf merkle-root index count siblings))

(define-read-only (code-hash (p principal))
  (contract-hash? p))

(define-read-only (built (version (buff 1)) (bytes (buff 20)))
  (principal-construct? version bytes))

(define-read-only (built-contract (version (buff 1)) (bytes (buff 20)) (name (string-ascii 40)))
  (principal-construct? version bytes name))

(define-read-only (owner-of-key (key (buff 33)))
  (principal-of? key))

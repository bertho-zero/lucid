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

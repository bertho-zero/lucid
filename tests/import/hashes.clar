;; clarity: 2
;; expect: lucid
;; lucid: 0x00.sha256()
;; lucid: .sha512()
;; lucid: .sha512_256()
;; lucid: .keccak256()
;; lucid: .hash160()
(define-read-only (digests) { a: (sha256 0x00), b: (sha256 u1), c: (sha512 0x00), d: (sha512/256 0x00), e: (keccak256 0x00), f: (hash160 0x00) })

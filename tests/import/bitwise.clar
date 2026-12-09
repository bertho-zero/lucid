;; clarity: 2
;; expect: lucid
;; lucid: 12 & 10
;; lucid: 12 | 10
;; lucid: 12 ^ 10
;; lucid: 15 & 7 & 3
;; lucid: ~5
;; lucid: 6 ^ 3
;; lucid: 1 << 4
;; lucid: 256 >> 2
(define-read-only (bits) (list (bit-and u12 u10) (bit-or u12 u10) (bit-xor u12 u10) (bit-and u15 u7 u3) (bit-or u1 u2 u4) (bit-xor u1 u3 u7)))
(define-read-only (bits-int) (list (bit-not 5) (xor 6 3)))
(define-read-only (shifts) (list (bit-shift-left u1 u4) (bit-shift-right u256 u2)))

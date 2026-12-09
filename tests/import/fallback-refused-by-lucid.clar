;; clarity: 2
;; expect: clarity lucidc: shift by 130
;; lucid: (define-read-only (shift) (bit-shift-left u1 u130))
(define-read-only (shift) (bit-shift-left u1 u130))

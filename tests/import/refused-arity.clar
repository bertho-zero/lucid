;; clarity: 2
;; expect: refused Clarity 7 refuses this Clarity, which Clarity 2 admitted: `one` expects 1 argument
(define-private (one (x uint)) x)
(define-public (escape) (begin (one u1 u2) (ok false)))

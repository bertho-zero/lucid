;; clarity: 2
;; expect: refused Clarity 7 refuses this Clarity, which Clarity 2 admitted: the branches of `if` return different types
(define-read-only (fetch) (if false {a: u1} {a: u1, b: true}))

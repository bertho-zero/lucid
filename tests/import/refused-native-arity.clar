;; clarity: 2
;; expect: refused Clarity 7 refuses this Clarity, which Clarity 2 admitted: `map-set` takes 3 arguments, found 4
(define-map m uint uint)
(define-public (s) (begin (map-set m u1 u2 u3) (ok true)))

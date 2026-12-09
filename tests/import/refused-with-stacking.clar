;; clarity: 4
;; expect: refused `with-stacking` was removed in Clarity 6
(define-public (stack) (as-contract? ((with-stacking u1)) true))

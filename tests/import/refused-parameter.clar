;; clarity: 2
;; expect: refused the parameter `amount` of `set` has the name of a definition
(define-data-var amount uint u0)
(define-public (set (amount uint)) (ok true))

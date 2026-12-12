;; clarity: 1
;; expect: refused `(stx-account …)` applies the function `stx-account` in Clarity 1, and the primitive `stx-account` in Clarity 7
;; dep: import-trait
(impl-trait .import-trait.account)
(define-public (stx-account) (ok true))
(define-public (check) (stx-account))

;; clarity: 1
;; expect: lucid
;; dep: import-trait
;; lucid: public fn stx_account(): Result<bool, uint> {
(impl-trait .import-trait.account)
(define-public (stx-account) (ok true))

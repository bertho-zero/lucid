;; Clarity dependency of Calls.luc (ASCII only: Clarity refuses accented characters).
(define-trait priced ((price (uint) (response uint uint))))
(define-map balances principal uint)
(define-public (credit (who principal) (amount uint))
  (begin
    (asserts! (> amount u0) (err u1))
    (ok (map-set balances who amount))))
(define-read-only (balance (who principal))
  (default-to u0 (map-get? balances who)))
(define-read-only (entry (who principal))
  {owner: who, amount: (balance who), tags: (list "a" "bc")})
(define-public (price (id uint)) (ok (+ id u1)))

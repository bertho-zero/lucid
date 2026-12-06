;; An exchange that docs/assets.md calls from `restrict assets`.
(define-public (swap (amount uint))
  (if (> amount u0) (ok amount) (err u1)))

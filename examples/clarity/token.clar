(define-constant OWNER tx-sender)

(define-constant OWNER_ONLY (err u100))

(define-constant ZERO_AMOUNT (err u101))

(define-fungible-token token u1000000)

(define-map mints principal uint)

(define-public (mint (to principal) (amount uint))
  (begin
    (asserts! (is-eq contract-caller OWNER) OWNER_ONLY)
    (asserts! (> amount u0) ZERO_AMOUNT)
    (try! (ft-mint? token amount to))
    (let ((previous (match (map-get? mints to) lucid-opt-0 lucid-opt-0 u0)))
      (map-set mints to (+ previous u1))
      (ok true))))

(define-read-only (count (who principal))
  (match (map-get? mints who) lucid-opt-1 lucid-opt-1 u0))

(define-read-only (balance (who principal))
  (ft-get-balance token who))


(define-constant DIRECT_BUYER_ONLY (err u410))

(define-constant SELF_PURCHASE (err u411))

(define-constant ZERO_PRICE (err u412))

(define-public (buy (id uint) (quote (tuple (seller principal) (price uint) (revision uint))))
  (let ((buyer contract-caller))
    (asserts! (is-eq buyer tx-sender) DIRECT_BUYER_ONLY)
    (asserts! (not (is-eq buyer (get seller quote))) SELF_PURCHASE)
    (asserts! (> (get price quote) u0) ZERO_PRICE)
    (try! (contract-call? .clarity-coin transfer (get price quote) buyer (get seller quote) none))
    (contract-call? .collectible settle-sale id quote buyer)))


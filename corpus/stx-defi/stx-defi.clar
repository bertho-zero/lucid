(define-map deposits (tuple (owner principal)) (tuple (amount uint)))

(define-map loans principal (tuple (amount uint) (last-interaction-block uint)))

(define-data-var total-deposits uint u0)

(define-data-var pool-reserve uint u0)

(define-data-var loan-interest-rate uint u10)

(define-constant ERR_NO_INTEREST (err u100))

(define-constant ERR_OVERPAY (err u200))

(define-constant ERR_OVERBORROW (err u300))

(define-private (deposit-of (who principal))
  (match (get amount (map-get? deposits (tuple (owner who)))) lucid-opt-0 lucid-opt-0 u0))

(define-private (loan-of (who principal))
  (match (map-get? loans who) lucid-opt-1 lucid-opt-1 (tuple (amount u0) (last-interaction-block u0))))

(define-private (pay-out (amount uint) (recipient principal))
  (as-contract? ((with-stx amount)) (try! (stx-transfer? amount current-contract recipient))))

(define-private (calculate-accrued-interest (principal uint) (start-block uint))
  (let ((elapsed-blocks (- burn-block-height start-block)))
    (let ((interest (/ (* (* principal (var-get loan-interest-rate)) elapsed-blocks) u10000)))
      (asserts! (not (is-eq start-block u0)) (ok u0))
      (ok interest))))

(define-public (deposit (amount uint))
  (let ((current-balance (deposit-of tx-sender)))
    (try! (stx-transfer? amount tx-sender current-contract))
    (map-set deposits (tuple (owner tx-sender)) (tuple (amount (+ current-balance amount))))
    (var-set total-deposits (+ (var-get total-deposits) amount))
    (ok true)))

(define-public (borrow (amount uint))
  (let ((allowed-borrow (/ (deposit-of tx-sender) u2)))
    (let ((loan (loan-of tx-sender)))
      (let ((accrued-interest (calculate-accrued-interest (get amount loan) (get last-interaction-block loan))))
        (let ((total-due_ (+ (get amount loan) (unwrap-panic accrued-interest))))
          (asserts! (<= amount allowed-borrow) ERR_OVERBORROW)
          (try! (pay-out amount tx-sender))
          (map-set loans tx-sender (tuple (amount amount) (last-interaction-block burn-block-height)))
          (ok true))))))

(define-read-only (get-balance-by-sender)
  (ok (map-get? deposits (tuple (owner tx-sender)))))

(define-read-only (get-balance)
  (ok (var-get total-deposits)))

(define-read-only (get-amount-owed)
  (let ((loan (loan-of tx-sender)))
    (let ((accrued-interest (calculate-accrued-interest (get amount loan) (get last-interaction-block loan))))
      (ok (+ (get amount loan) (unwrap-panic accrued-interest))))))

(define-public (repay (amount uint))
  (let ((loan (loan-of tx-sender)))
    (let ((accrued-interest (unwrap! (calculate-accrued-interest (get amount loan) (get last-interaction-block loan)) ERR_NO_INTEREST)))
      (let ((total-due (+ (get amount loan) accrued-interest)))
        (asserts! (>= total-due amount) ERR_OVERPAY)
        (try! (stx-transfer? amount tx-sender current-contract))
        (map-set loans tx-sender (tuple (amount (- total-due amount)) (last-interaction-block burn-block-height)))
        (var-set pool-reserve (+ (var-get pool-reserve) accrued-interest))
        (ok true)))))

(define-public (claim-yield)
  (let ((yield-amount (/ (* (var-get pool-reserve) (deposit-of tx-sender)) (var-get total-deposits))))
    (try! (pay-out yield-amount tx-sender))
    (var-set pool-reserve (- (var-get pool-reserve) yield-amount))
    (ok true)))


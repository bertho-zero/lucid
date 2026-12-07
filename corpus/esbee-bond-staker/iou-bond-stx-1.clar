(define-constant ERR_UNAUTHORIZED (err u7000))

(define-constant ERR_NOT_TRANSFERABLE (err u7001))

(define-constant CONTROLLER .esbee-dao-bond-staker-1)

(define-fungible-token bond-stx)

(define-public (transfer (amount_ uint) (sender_ principal) (recipient_ principal) (memo_ (optional (buff 34))))
  ERR_NOT_TRANSFERABLE)

(define-read-only (get-name)
  (ok "Bond STX"))

(define-read-only (get-symbol)
  (ok "bondSTX"))

(define-read-only (get-decimals)
  (ok u6))

(define-read-only (get-balance (who principal))
  (ok (ft-get-balance bond-stx who)))

(define-read-only (get-total-supply)
  (ok (ft-get-supply bond-stx)))

(define-read-only (get-token-uri)
  (ok none))

(define-public (mint (amount uint) (recipient principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (ft-mint? bond-stx amount recipient)))

(define-public (burn (amount uint) (owner principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (ft-burn? bond-stx amount owner)))


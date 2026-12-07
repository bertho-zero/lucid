(define-constant ERR_UNAUTHORIZED (err u6000))

(define-constant ERR_NOT_TRANSFERABLE (err u6001))

(define-constant CONTROLLER .esbee-dao-bond-staker-1)

(define-fungible-token bond-btc)

(define-fungible-token bond-btc-locked)

(define-public (transfer (amount_ uint) (sender_ principal) (recipient_ principal) (memo_ (optional (buff 34))))
  ERR_NOT_TRANSFERABLE)

(define-read-only (get-name)
  (ok "Bond sBTC"))

(define-read-only (get-symbol)
  (ok "bondBTC"))

(define-read-only (get-decimals)
  (ok u8))

(define-read-only (get-balance (who principal))
  (ok (ft-get-balance bond-btc who)))

(define-read-only (get-total-supply)
  (ok (ft-get-supply bond-btc)))

(define-read-only (get-token-uri)
  (ok none))

(define-read-only (get-locked-balance (who principal))
  (ok (ft-get-balance bond-btc-locked who)))

(define-read-only (get-locked-supply)
  (ok (ft-get-supply bond-btc-locked)))

(define-public (mint (amount uint) (recipient principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (ft-mint? bond-btc amount recipient)))

(define-public (burn (amount uint) (owner principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (ft-burn? bond-btc amount owner)))

(define-public (lock (amount uint) (member principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (try! (ft-burn? bond-btc amount member))
    (ft-mint? bond-btc-locked amount member)))

(define-public (unlock (amount uint) (member principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (try! (ft-burn? bond-btc-locked amount member))
    (ft-mint? bond-btc amount member)))

(define-public (burn-locked (amount uint) (member principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (ft-burn? bond-btc-locked amount member)))


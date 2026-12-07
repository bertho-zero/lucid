;; Clarity Coin (CC), a SIP-010 token that only the deployer can mint.

(impl-trait 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)

;; The token, 6 decimals.
(define-fungible-token clarity-coin)

;; The caller is not the deployer.
(define-constant ERR_OWNER_ONLY (err u100))

;; The caller is not the holder whose tokens would move.
(define-constant ERR_NOT_TOKEN_OWNER (err u101))

;; The deployer, the only principal allowed to call `mint`.
(define-constant CONTRACT_OWNER tx-sender)

(define-constant TOKEN_URI u"https://hiro.so")

(define-constant TOKEN_NAME "Clarity Coin")

(define-constant TOKEN_SYMBOL "CC")

(define-constant TOKEN_DECIMALS u6)

;; Returns the balance of `who`, in micro-CC.
(define-read-only (get-balance (who principal))
  (ok (ft-get-balance clarity-coin who)))

(define-read-only (get-total-supply)
  (ok (ft-get-supply clarity-coin)))

(define-read-only (get-name)
  (ok TOKEN_NAME))

(define-read-only (get-symbol)
  (ok TOKEN_SYMBOL))

(define-read-only (get-decimals)
  (ok TOKEN_DECIMALS))

(define-read-only (get-token-uri)
  (ok (some TOKEN_URI)))

;; Creates `amount` micro-CC for `recipient`.
(define-public (mint (amount uint) (recipient principal))
  (begin
    (asserts! (is-eq tx-sender CONTRACT_OWNER) ERR_OWNER_ONLY)
    (ft-mint? clarity-coin amount recipient)))

;; Moves `amount` micro-CC from `sender` to `recipient`.
(define-public (transfer (amount uint) (sender principal) (recipient principal) (memo (optional (buff 34))))
  (begin
    (asserts! (or (is-eq tx-sender sender) (is-eq contract-caller sender)) ERR_NOT_TOKEN_OWNER)
    (try! (ft-transfer? clarity-coin amount sender recipient))
    (match memo to-print (print to-print) 0x)
    (ok true)))


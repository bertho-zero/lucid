(define-constant ERR_UNAUTHORIZED (err u3000))

(define-constant CONTROLLER .esbee-dao-bond-staker-1)

(define-constant BRIDGE .bond-bridge-1)

(define-read-only (get-balance)
  (unwrap-panic (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token get-balance current-contract)))

(define-read-only (get-controller)
  CONTROLLER)

(define-read-only (get-bridge)
  BRIDGE)

(define-public (payout (amount uint) (recipient principal))
  (begin
    (asserts! (is-eq contract-caller CONTROLLER) ERR_UNAUTHORIZED)
    (try! (as-contract? ((with-ft 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token "sbtc-token" amount)) (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer amount tx-sender recipient none))))
    (print { topic: "payout", amount: amount, recipient: recipient })
    (ok amount)))

(define-public (request-btc-withdrawal (amount uint) (recipient { version: (buff 1), hashbytes: (buff 32) }) (max-fee uint))
  (begin
    (asserts! (is-eq contract-caller BRIDGE) ERR_UNAUTHORIZED)
    (let ((request-id (try! (as-contract? ((with-ft 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token "sbtc-token" (+ amount max-fee))) (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal initiate-withdrawal-request amount recipient max-fee))))))
      (print { topic: "request-btc-withdrawal", request-id: request-id, amount: amount, max-fee: max-fee, recipient: recipient })
      (ok request-id))))


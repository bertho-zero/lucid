;; Stub of SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal, written for the corpus.
;;
;; Clarinet 4.2.0 embeds sbtc-registry, sbtc-token and sbtc-deposit in its simnet, but not
;; sbtc-withdrawal, which it would fetch from the network. This contract stands in for it, at the
;; same identifier (seeded into .cache/requirements): it is not the sBTC contract and copies none of
;; its code. It keeps the signature of `initiate-withdrawal-request`, the only function that
;; `bond-treasury-1` calls, and holds the withdrawal role of the embedded registry, which grants it to
;; this identifier: a request locks `amount + max-fee` of the sender's sBTC and is recorded in the
;; registry, as on mainnet. `stub-accept` and `stub-reject` play the signers' verdict for the
;; scenarios, through the same protocol functions of the token and the registry.

(define-constant ERR_NOT_SIGNER (err u9000))
(define-constant ERR_UNKNOWN_REQUEST (err u9001))
(define-constant ERR_DUST (err u9002))

(define-constant WITHDRAWAL_ROLE 0x02)
(define-constant DUST_LIMIT u546)

;; Locks `amount + max-fee` sats of the caller and records the request; returns its id.
(define-public (initiate-withdrawal-request
    (amount uint)
    (recipient { version: (buff 1), hashbytes: (buff 32) })
    (max-fee uint))
  (begin
    (asserts! (> amount DUST_LIMIT) ERR_DUST)
    (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token protocol-lock
      (+ amount max-fee) tx-sender WITHDRAWAL_ROLE))
    (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry create-withdrawal-request
      amount max-fee tx-sender recipient burn-block-height)))

(define-private (signer-only)
  (ok (asserts!
    (is-eq tx-sender (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry get-current-signer-principal))
    ERR_NOT_SIGNER)))

;; The signers paid the request out on Bitcoin for `fee` sats: the locked sats are burnt and the
;; unspent part of `max-fee` is minted back to the sender.
(define-public (stub-accept (request-id uint) (fee uint))
  (let ((request (unwrap! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry get-withdrawal-request request-id) ERR_UNKNOWN_REQUEST))
        (sender (get sender request))
        (max-fee (get max-fee request)))
    (try! (signer-only))
    (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token protocol-burn-locked
      (+ (get amount request) max-fee) sender WITHDRAWAL_ROLE))
    (if (> max-fee fee)
      (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token protocol-mint
        (- max-fee fee) sender WITHDRAWAL_ROLE))
      true)
    (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry complete-withdrawal-accept
      request-id 0xcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc u0 u0 fee
      0xdddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd burn-block-height
      0xdddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd)))

;; The signers refused the request: the locked sats return to the sender.
(define-public (stub-reject (request-id uint))
  (let ((request (unwrap! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry get-withdrawal-request request-id) ERR_UNKNOWN_REQUEST)))
    (try! (signer-only))
    (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token protocol-unlock
      (+ (get amount request) (get max-fee request)) (get sender request) WITHDRAWAL_ROLE))
    (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry complete-withdrawal-reject
      request-id u0)))

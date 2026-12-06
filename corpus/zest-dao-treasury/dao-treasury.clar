(use-trait FtTrait .ft-trait.ft-trait)

(define-constant ERR_AUTH (err u300001))

(define-constant ZEST_STX_WRAPPER_CONTRACT .wstx)

(define-private (check-dao-auth)
  (begin
    (asserts! (is-eq tx-sender .dao-executor) ERR_AUTH)
    (ok true)))

(define-public (withdraw (token <FtTrait>) (amount uint) (recipient principal))
  (let ((asset-contract (contract-of token)))
    (try! (check-dao-auth))
    (try! (if (is-eq asset-contract ZEST_STX_WRAPPER_CONTRACT)
        (as-contract? ((with-stx amount)) (try! (contract-call? token transfer amount tx-sender recipient none)))
        (as-contract? ((with-ft asset-contract "*" amount)) (try! (contract-call? token transfer amount tx-sender recipient none)))))
    (print (tuple (action "dao-treasury-withdraw") (caller tx-sender) (data (tuple (token (contract-of token)) (amount amount) (recipient recipient)))))
    (ok true)))


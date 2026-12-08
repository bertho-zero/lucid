(define-trait proposal-trait ((execute (principal) (response bool uint))))

(define-constant DEPLOYER tx-sender)

(define-constant UNAUTHORISED (err u1000))

(define-constant ALREADY_EXECUTED (err u1001))

(define-constant ALREADY_STARTED (err u1002))

(define-data-var started bool false)

(define-map extensions principal bool)

(define-map executed principal uint)

(define-read-only (is-extension (extension principal))
  (default-to false (map-get? extensions extension)))

(define-read-only (executed-at (proposal principal))
  (map-get? executed proposal))

(define-public (set-extension (extension principal) (enabled bool))
  (begin
    (asserts! (authorised) UNAUTHORISED)
    (map-set extensions extension enabled)
    (print { event: "extension", extension: extension, enabled: enabled })
    (ok true)))

(define-public (execute (proposal <proposal-trait>) (sender principal))
  (begin
    (asserts! (authorised) UNAUTHORISED)
    (asserts! (map-insert executed (contract-of proposal) stacks-block-height) ALREADY_EXECUTED)
    (print { event: "execute", proposal: proposal, sender: sender })
    (as-contract? ((with-all-assets-unsafe)) (try! (contract-call? proposal execute sender)))))

(define-public (start (proposal <proposal-trait>))
  (let ((sender tx-sender))
    (asserts! (is-eq sender DEPLOYER) UNAUTHORISED)
    (asserts! (not (var-get started)) ALREADY_STARTED)
    (var-set started true)
    (as-contract? ((with-all-assets-unsafe)) (try! (execute proposal sender)))))

(define-private (authorised)
  (or (is-eq tx-sender current-contract) (is-extension contract-caller)))


(use-trait ProposalTrait .proposal-trait.proposal-trait)

(use-trait ExtensionTrait .extension-trait.extension-trait)

(define-constant ERR_UNAUTHORISED (err u1000))

(define-constant ERR_ALREADY_EXECUTED (err u1001))

(define-constant ERR_INVALID_EXTENSION (err u1002))

(define-data-var executive principal tx-sender)

(define-map executed-proposals principal uint)

(define-map extensions principal bool)

(define-private (is-self-or-extension)
  (begin
    (asserts! (or (is-eq tx-sender current-contract) (is-extension contract-caller)) ERR_UNAUTHORISED)
    (ok true)))

(define-read-only (is-extension (extension principal))
  (match (map-get? extensions extension) lucid-opt-0 lucid-opt-0 false))

(define-public (set-extension (extension principal) (enabled bool))
  (begin
    (try! (is-self-or-extension))
    (print (tuple (event "extension") (extension extension) (enabled enabled)))
    (ok (map-set extensions extension enabled))))

(define-private (set-extensions-iter (item (tuple (extension principal) (enabled bool))))
  (begin
    (print (tuple (event "extension") (extension (get extension item)) (enabled (get enabled item))))
    (map-set extensions (get extension item) (get enabled item))))

(define-public (set-extensions (extension-list (list 200 (tuple (extension principal) (enabled bool)))))
  (begin
    (try! (is-self-or-extension))
    (ok (map set-extensions-iter extension-list))))

(define-read-only (executed-at (proposal <ProposalTrait>))
  (map-get? executed-proposals (contract-of proposal)))

(define-public (execute (proposal <ProposalTrait>) (sender principal))
  (begin
    (try! (is-self-or-extension))
    (asserts! (map-insert executed-proposals (contract-of proposal) stacks-block-height) ERR_ALREADY_EXECUTED)
    (print (tuple (event "execute") (proposal proposal)))
    (as-contract? ((with-all-assets-unsafe)) (try! (contract-call? proposal execute sender)))))

(define-public (construct (proposal <ProposalTrait>))
  (let ((sender tx-sender))
    (asserts! (is-eq sender (var-get executive)) ERR_UNAUTHORISED)
    (var-set executive current-contract)
    (as-contract? ((with-all-assets-unsafe)) (try! (execute proposal sender)))))

(define-public (request-extension-callback (extension <ExtensionTrait>) (memo (buff 34)))
  (let ((sender tx-sender))
    (asserts! (is-extension contract-caller) ERR_INVALID_EXTENSION)
    (asserts! (is-eq contract-caller (contract-of extension)) ERR_INVALID_EXTENSION)
    (as-contract? ((with-all-assets-unsafe)) (try! (contract-call? extension callback sender memo)))))


(use-trait ProposalScript .dao-traits.proposal-script)

(define-constant DEPLOYER tx-sender)

(define-constant MAX_SIGNERS u20)

(define-constant TIMELOCK u86400)

(define-constant IMPL_UPDATE_TIMELOCK u604800)

(define-constant ERR_DAO (err u100001))

(define-constant ERR_SIGNER (err u100002))

(define-constant ERR_SANITY_SIGNER (err u100003))

(define-constant ERR_SANITY_PROPOSAL (err u100004))

(define-constant ERR_PROPOSAL_EXPIRED (err u100005))

(define-constant ERR_IMPL_UPDATE_PENDING (err u100006))

(define-constant ERR_IMPL_UPDATE_NOT_READY (err u100007))

(define-data-var threshold uint u0)

(define-data-var signer-count uint u0)

(define-data-var nonce uint u0)

(define-data-var default-expiry-duration uint u2592000)

(define-data-var pending-impl-update (optional (tuple (new-impl principal) (scheduled-at uint))) none)

(define-map signers principal bool)

(define-map proposals uint (tuple (script principal) (approvals (list 20 principal)) (executed bool) (created-at uint) (urgent bool) (expires-at uint)))

(define-private (check-dao-auth)
  (begin
    (asserts! (is-eq tx-sender .dao-executor) ERR_DAO)
    (ok true)))

(define-private (check-signer-auth)
  (begin
    (asserts! (is-signer tx-sender) ERR_SIGNER)
    (ok true)))

(define-private (set-signer (signer principal))
  (unwrap-panic (if (map-insert signers signer true)
      (ok true)
      (err ERR_SANITY_SIGNER))))

(define-read-only (get-threshold)
  (var-get threshold))

(define-read-only (get-signer-count)
  (var-get signer-count))

(define-read-only (get-nonce)
  (var-get nonce))

(define-read-only (is-signer (addr principal))
  (match (map-get? signers addr) lucid-opt-0 lucid-opt-0 false))

(define-read-only (get-proposal (id uint))
  (map-get? proposals id))

(define-read-only (get-approval-count (id uint))
  (match (map-get? proposals id) proposal (some (len (get approvals proposal))) none))

(define-read-only (has-approved (signer principal) (id uint))
  (match (map-get? proposals id) proposal (is-some (index-of? (get approvals proposal) signer)) false))

(define-read-only (get-pending-impl-update)
  (var-get pending-impl-update))

(define-public (init (signer-list (list 20 principal)) (new-threshold uint))
  (let ((count (len signer-list)))
    (asserts! (and (and (and (is-eq DEPLOYER tx-sender) (> new-threshold u0)) (<= new-threshold count)) (is-eq (var-get threshold) u0)) ERR_SANITY_SIGNER)
    (map set-signer signer-list)
    (var-set threshold new-threshold)
    (var-set signer-count count)
    (ok true)))

(define-public (add-signer (addr principal))
  (begin
    (try! (check-dao-auth))
    (asserts! (not (is-signer addr)) ERR_SANITY_SIGNER)
    (asserts! (< (var-get signer-count) MAX_SIGNERS) ERR_SANITY_SIGNER)
    (map-set signers addr true)
    (var-set signer-count (+ (var-get signer-count) u1))
    (print (tuple (action "dao-add-signer") (caller tx-sender) (data (tuple (signer addr) (signers-count (var-get signer-count)) (threshold (var-get threshold))))))
    (ok true)))

(define-public (remove-signer (addr principal))
  (let ((count (var-get signer-count)))
    (let ((current-threshold (var-get threshold)))
      (try! (check-dao-auth))
      (asserts! (is-signer addr) ERR_SANITY_SIGNER)
      (asserts! (> count u1) ERR_SANITY_SIGNER)
      (asserts! (>= (- count u1) current-threshold) ERR_SANITY_SIGNER)
      (map-delete signers addr)
      (var-set signer-count (- count u1))
      (print (tuple (action "dao-remove-signer") (caller tx-sender) (data (tuple (signer addr) (signers-count (- count u1)) (threshold current-threshold)))))
      (ok true))))

(define-public (set-threshold (new-threshold uint))
  (begin
    (try! (check-dao-auth))
    (asserts! (> new-threshold u0) ERR_SANITY_SIGNER)
    (asserts! (<= new-threshold (var-get signer-count)) ERR_SANITY_SIGNER)
    (print (tuple (action "dao-set-threshold") (caller tx-sender) (data (tuple (old-threshold (var-get threshold)) (new-threshold new-threshold) (signers-count (var-get signer-count))))))
    (var-set threshold new-threshold)
    (ok true)))

(define-public (set-default-expiry-duration (duration uint))
  (begin
    (try! (check-dao-auth))
    (asserts! (>= duration TIMELOCK) ERR_SANITY_PROPOSAL)
    (print (tuple (action "dao-set-default-expiry-duration") (caller tx-sender) (data (tuple (old-duration (var-get default-expiry-duration)) (new-duration duration)))))
    (var-set default-expiry-duration duration)
    (ok true)))

(define-public (schedule-impl-update (new-impl principal))
  (let ((now stacks-block-time))
    (try! (check-dao-auth))
    (asserts! (is-none (var-get pending-impl-update)) ERR_IMPL_UPDATE_PENDING)
    (var-set pending-impl-update (some (tuple (new-impl new-impl) (scheduled-at now))))
    (print (tuple (action "dao-schedule-impl-update") (caller tx-sender) (data (tuple (new-impl new-impl) (scheduled-at now) (executable-at (+ now IMPL_UPDATE_TIMELOCK))))))
    (ok true)))

(define-public (execute-impl-update)
  (let ((now stacks-block-time))
    (let ((update (unwrap! (var-get pending-impl-update) ERR_SANITY_PROPOSAL)))
      (try! (check-dao-auth))
      (asserts! (>= now (+ (get scheduled-at update) IMPL_UPDATE_TIMELOCK)) ERR_IMPL_UPDATE_NOT_READY)
      (try! (contract-call? .dao-executor set-impl (get new-impl update)))
      (var-set pending-impl-update none)
      (print (tuple (action "dao-execute-impl-update") (caller tx-sender) (data (tuple (new-impl (get new-impl update)) (executed-at now)))))
      (ok true))))

(define-public (cancel-impl-update)
  (begin
    (try! (check-dao-auth))
    (asserts! (is-some (var-get pending-impl-update)) ERR_SANITY_PROPOSAL)
    (print (tuple (action "dao-cancel-impl-update") (caller tx-sender) (data (tuple (cancelled-impl (get new-impl (unwrap-panic (var-get pending-impl-update))))))))
    (var-set pending-impl-update none)
    (ok true)))

(define-public (propose (script principal) (urgent bool))
  (let ((id (var-get nonce)))
    (let ((now stacks-block-time))
      (let ((expiry (+ now (var-get default-expiry-duration))))
        (try! (check-signer-auth))
        (map-set proposals id (tuple (script script) (approvals (list tx-sender)) (executed false) (created-at now) (urgent urgent) (expires-at expiry)))
        (var-set nonce (+ id u1))
        (ok id)))))

(define-public (approve (id uint))
  (let ((proposal (unwrap-panic (map-get? proposals id))))
    (let ((approvals (get approvals proposal)))
      (let ((napprovals (unwrap-panic (as-max-len? (append approvals tx-sender) u20))))
        (try! (check-signer-auth))
        (asserts! (< stacks-block-time (get expires-at proposal)) ERR_PROPOSAL_EXPIRED)
        (asserts! (and (not (get executed proposal)) (is-none (index-of? approvals tx-sender))) ERR_SANITY_PROPOSAL)
        (map-set proposals id (merge proposal (tuple (approvals napprovals))))
        (ok true)))))

(define-public (execute (id uint) (script <ProposalScript>))
  (let ((proposal (unwrap-panic (map-get? proposals id))))
    (let ((mature-at (+ (get created-at proposal) TIMELOCK)))
      (let ((current-threshold (var-get threshold)))
        (let ((approvals (len (get approvals proposal))))
          (let ((now stacks-block-time))
            (try! (check-signer-auth))
            (asserts! (< now (get expires-at proposal)) ERR_PROPOSAL_EXPIRED)
            (asserts! (and (and (and (not (get executed proposal)) (is-eq (contract-of script) (get script proposal))) (>= approvals current-threshold)) (or (>= now mature-at) (get urgent proposal))) ERR_SANITY_PROPOSAL)
            (map-set proposals id (merge proposal (tuple (executed true))))
            (contract-call? .dao-executor execute-proposal script)))))))


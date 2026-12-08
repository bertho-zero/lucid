(use-trait Proposal .dao.proposal-trait)

(define-constant NOT_DAO (err u2000))

(define-constant NOT_MEMBER (err u2001))

(define-map members principal bool)

(define-read-only (is-member (who principal))
  (default-to false (map-get? members who)))

(define-public (set-member (member principal) (enabled bool))
  (begin
    (asserts! (is-eq tx-sender .dao) NOT_DAO)
    (map-set members member enabled)
    (ok true)))

(define-public (submit (proposal <Proposal>))
  (let ((member contract-caller))
    (asserts! (is-member member) NOT_MEMBER)
    (contract-call? .dao execute proposal member)))


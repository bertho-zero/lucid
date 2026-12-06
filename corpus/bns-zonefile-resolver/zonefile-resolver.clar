(define-constant ERR_NOT_AUTHORIZED (err u100))

(define-constant ERR_NO_ZONEFILE_FOUND (err u101))

(define-constant ERR_NO_NAME (err u102))

(define-constant ERR_NO_NAMESPACE (err u103))

(define-constant ERR_NAME_REVOKED (err u104))

(define-constant ERR_MIGRATION_IN_PROGRESS (err u105))

(define-constant ERR_INVALID_PERIOD (err u106))

(define-map zonefile (tuple (name (buff 48)) (namespace (buff 20))) (tuple (owner principal) (zonefile (optional (buff 8192))) (revoked bool)))

(define-read-only (resolve-name (name (buff 48)) (namespace (buff 20)))
  (let ((name-resolve (unwrap! (contract-call? .BNS-V2 can-resolve-name namespace name) ERR_NO_NAME)))
    (let ((current-zonefile (unwrap! (map-get? zonefile (tuple (name name) (namespace namespace))) ERR_NO_ZONEFILE_FOUND)))
      (asserts! (or (is-eq (get renewal name-resolve) u0) (<= burn-block-height (get renewal name-resolve))) ERR_INVALID_PERIOD)
      (asserts! (not (get revoked current-zonefile)) ERR_NAME_REVOKED)
      (ok (if (is-eq (get owner name-resolve) (get owner current-zonefile))
          (get zonefile current-zonefile)
          none)))))

(define-public (update-zonefile (name (buff 48)) (namespace (buff 20)) (new-zonefile (optional (buff 8192))))
  (let ((namespace-props (get properties (try! (contract-call? .BNS-V2 get-namespace-properties namespace)))))
    (let ((name-properties (unwrap! (contract-call? .BNS-V2 get-bns-info name namespace) ERR_NO_NAME)))
      (let ((name-owner (get owner name-properties)))
        (let ((renewal (get renewal-height name-properties)))
          (let ((current-zonefile (map-get? zonefile (tuple (name name) (namespace namespace)))))
            (asserts! (or (is-eq (get lifetime namespace-props) u0) (<= burn-block-height (+ renewal u5000))) ERR_INVALID_PERIOD)
            (match current-zonefile c-zonefile (begin
                (asserts! (not (get revoked c-zonefile)) ERR_NAME_REVOKED)
                true) true)
            (match (get namespace-manager namespace-props) manager (asserts! (is-eq contract-caller manager) ERR_NOT_AUTHORIZED) (asserts! (is-eq contract-caller name-owner) ERR_NOT_AUTHORIZED))
            (map-set zonefile (tuple (name name) (namespace namespace)) (tuple (owner name-owner) (zonefile new-zonefile) (revoked false)))
            (print (tuple (topic "update-zonefile") (name name) (namespace namespace) (new-zonefile new-zonefile)))
            (ok true)))))))

(define-public (revoke-name (name (buff 48)) (namespace (buff 20)))
  (let ((namespace-props (get properties (try! (contract-call? .BNS-V2 get-namespace-properties namespace)))))
    (let ((name-owner (get owner (unwrap! (contract-call? .BNS-V2 get-bns-info name namespace) ERR_NO_NAME))))
      (match (get namespace-manager namespace-props) manager (asserts! (is-eq contract-caller manager) ERR_NOT_AUTHORIZED) (asserts! (or (is-eq contract-caller name-owner) (is-eq contract-caller (get namespace-import namespace-props))) ERR_NOT_AUTHORIZED))
      (map-set zonefile (tuple (name name) (namespace namespace)) (tuple (owner name-owner) (zonefile none) (revoked true)))
      (print (tuple (topic "revoke-name") (name name) (namespace namespace) (zonefile 0x)))
      (ok true))))


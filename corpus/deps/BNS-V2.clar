;; Bouchon de BNS-V2 pour le corpus Lucid (compilation et simnet de zonefile-resolver).
;; Les deux maps et les signatures des trois fonctions lues par zonefile-resolver sont
;; recopiees de Trust-Machines/BNS-V2 (MIT), contracts/BNS-V2.clar ; le reste du contrat
;; (1 879 lignes, Clarity 2) est omis. Les deux fonctions stub-* n'existent pas dans l'original.
(define-constant ERR-NO-NAME (err u106))
(define-constant ERR-NAMESPACE-NOT-FOUND (err u113))

(define-map name-properties
    { name: (buff 48), namespace: (buff 20) }
    {
        registered-at: (optional uint),
        imported-at: (optional uint),
        hashed-salted-fqn-preorder: (optional (buff 20)),
        preordered-by: (optional principal),
        renewal-height: uint,
        stx-burn: uint,
        owner: principal,
    }
)

(define-map namespaces (buff 20)
    {
        namespace-manager: (optional principal),
        manager-transferable: bool,
        manager-frozen: bool,
        namespace-import: principal,
        revealed-at: uint,
        launched-at: (optional uint),
        lifetime: uint,
        can-update-price-function: bool,
        price-function:
            {
                buckets: (list 16 uint),
                base: uint,
                coeff: uint,
                nonalpha-discount: uint,
                no-vowel-discount: uint
            }
    }
)

(define-read-only (can-resolve-name (namespace (buff 20)) (name (buff 48)))
    (let
        (
            (namespace-props (unwrap! (map-get? namespaces namespace) ERR-NAMESPACE-NOT-FOUND))
            (name-props (unwrap! (map-get? name-properties {name: name, namespace: namespace}) ERR-NO-NAME))
        )
        (ok
            (if (is-eq u0 (get lifetime namespace-props))
                {renewal: u0, owner: (get owner name-props)}
                {renewal: (get renewal-height name-props), owner: (get owner name-props)}
            )
        )
    )
)

(define-read-only (get-namespace-properties (namespace (buff 20)))
    (let
        (
            (namespace-props (unwrap! (map-get? namespaces namespace) ERR-NAMESPACE-NOT-FOUND))
        )
        (ok { namespace: namespace, properties: namespace-props })
    )
)

(define-read-only (get-bns-info (name (buff 48)) (namespace (buff 20)))
    (map-get? name-properties {name: name, namespace: namespace})
)

(define-public (stub-set-namespace (namespace (buff 20)) (manager (optional principal)) (import principal) (lifetime uint))
    (ok (map-set namespaces namespace {
        namespace-manager: manager, manager-transferable: true, manager-frozen: false,
        namespace-import: import, revealed-at: u1, launched-at: (some u1), lifetime: lifetime,
        can-update-price-function: false,
        price-function: { buckets: (list u1), base: u1, coeff: u1, nonalpha-discount: u1, no-vowel-discount: u1 } }))
)

(define-public (stub-set-name (name (buff 48)) (namespace (buff 20)) (owner principal) (renewal-height uint))
    (ok (map-set name-properties {name: name, namespace: namespace} {
        registered-at: (some u1), imported-at: none, hashed-salted-fqn-preorder: none, preordered-by: none,
        renewal-height: renewal-height, stx-burn: u0, owner: owner }))
)

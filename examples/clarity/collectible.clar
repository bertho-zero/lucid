(impl-trait 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait.nft-trait)

(define-constant SENDER_ONLY (err u101))

(define-constant OWNER_ONLY (err u400))

(define-constant ZERO_PRICE (err u401))

(define-constant NO_LISTING (err u402))

(define-constant QUOTE_MISMATCH (err u403))

(define-constant MARKET_ONLY (err u404))

(define-constant BUYER_MISMATCH (err u405))

(define-non-fungible-token artwork uint)

(define-data-var last-id uint u0)

(define-map listings uint (tuple (seller principal) (price uint) (revision uint)))

(define-data-var last-revision uint u0)

(define-read-only (get-last-token-id)
  (ok (var-get last-id)))

(define-read-only (get-owner (id uint))
  (ok (nft-get-owner? artwork id)))

(define-read-only (get-token-uri (id uint))
  (ok none))

(define-read-only (get-listing (id uint))
  (map-get? listings id))

(define-public (mint)
  (let ((next (+ (var-get last-id) u1)))
    (try! (nft-mint? artwork next contract-caller))
    (var-set last-id next)
    (ok next)))

(define-private (move (id uint) (sender principal) (recipient principal))
  (begin
    (try! (nft-transfer? artwork id sender recipient))
    (map-delete listings id)
    (ok true)))

(define-public (transfer (id uint) (sender principal) (recipient principal))
  (begin
    (asserts! (is-eq contract-caller sender) SENDER_ONLY)
    (move id sender recipient)))

(define-public (list-for-sale (id uint) (price uint))
  (let ((seller contract-caller))
    (asserts! (is-eq (nft-get-owner? artwork id) (some seller)) OWNER_ONLY)
    (asserts! (> price u0) ZERO_PRICE)
    (let ((revision (+ (var-get last-revision) u1)))
      (let ((quote (tuple (seller seller) (price price) (revision revision))))
        (map-set listings id quote)
        (var-set last-revision revision)
        (ok quote)))))

(define-public (cancel-sale (id uint) (revision uint))
  (let ((quote (unwrap! (map-get? listings id) NO_LISTING)))
    (asserts! (is-eq contract-caller (get seller quote)) OWNER_ONLY)
    (asserts! (is-eq (get revision quote) revision) QUOTE_MISMATCH)
    (ok (map-delete listings id))))

(define-public (settle-sale (id uint) (quote (tuple (seller principal) (price uint) (revision uint))) (buyer principal))
  (begin
    (asserts! (is-eq contract-caller .marketplace) MARKET_ONLY)
    (asserts! (is-eq buyer tx-sender) BUYER_MISMATCH)
    (asserts! (is-eq (map-get? listings id) (some quote)) QUOTE_MISMATCH)
    (move id (get seller quote) buyer)))


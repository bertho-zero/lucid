(impl-trait .nft-trait.nft-trait)

(use-trait CommissionTrait .commission-trait.commission)

(define-non-fungible-token Megapont-Ape-Club uint)

(define-map token-count principal uint)

(define-map market uint (tuple (price uint) (commission principal)))

(define-constant CONTRACT_OWNER tx-sender)

(define-constant ERR_SOLD_OUT (err u300))

(define-constant ERR_WRONG_COMMISSION (err u301))

(define-constant ERR_NOT_AUTHORIZED (err u401))

(define-constant ERR_NOT_FOUND (err u404))

(define-constant ERR_METADATA_FROZEN (err u505))

(define-constant ERR_MINT_ALREADY_SET (err u506))

(define-constant ERR_LISTING (err u507))

(define-constant APE_LIMIT u2500)

(define-constant WALLET_1 'SP39E0V32MC31C5XMZEN1TQ3B0PW2RQSJB8TKQEV9)

(define-constant WALLET_2 'SP1C39PEYB976REP9B19QMFDJHHF27A63WANDGTX4)

(define-constant WALLET_3 'SP11QRBEVACSP2MAYB1FE64PZGXXRWE4R3HY5E68H)

(define-constant WALLET_4 'SP2J56JG0SMAVW0DXXJ7W18W2CQHD1FE83FZCFV26)

(define-data-var last-id uint u0)

(define-data-var mintpass-sale-active bool false)

(define-data-var metadata-frozen bool false)

(define-data-var base-uri (string-ascii 80) "ipfs://Qmad43sssgNbG9TpC6NfeiTi9X6f9vPYuzgW2S19BEi49m/{id}")

(define-constant CONTRACT_URI "ipfs://QmSeXmYpkaxvH3xv8ikwDodJZjp9pqxooVvqLHq3Gvg6So")

(define-constant PROOF_HASH "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")

(define-map mint-address bool principal)

(define-read-only (get-balance (account principal))
  (match (map-get? token-count account) lucid-opt-0 lucid-opt-0 u0))

(define-private (trnsfr (id uint) (sender principal) (recipient principal))
  (match (nft-transfer? Megapont-Ape-Club id sender recipient) success (let ((sender-balance (get-balance sender)))
      (let ((recipient-balance (get-balance recipient)))
        (map-set token-count sender (- sender-balance u1))
        (map-set token-count recipient (+ recipient-balance u1))
        (ok success))) error (err error)))

(define-public (transfer (id uint) (sender principal) (recipient principal))
  (begin
    (asserts! (is-eq tx-sender sender) ERR_NOT_AUTHORIZED)
    (asserts! (is-none (map-get? market id)) ERR_LISTING)
    (trnsfr id sender recipient)))

(define-read-only (get-owner (id uint))
  (ok (nft-get-owner? Megapont-Ape-Club id)))

(define-read-only (get-last-token-id)
  (ok (var-get last-id)))

(define-read-only (get-token-uri (id uint))
  (ok (some (var-get base-uri))))

(define-read-only (get-contract-uri)
  (ok CONTRACT_URI))

(define-private (pay (amount uint) (wallet principal))
  (stx-transfer? amount tx-sender wallet))

(define-public (mint (new-owner principal))
  (let ((next-id (+ u1 (var-get last-id))))
    (asserts! (called-from-mint) ERR_NOT_AUTHORIZED)
    (asserts! (< (var-get last-id) APE_LIMIT) ERR_SOLD_OUT)
    (match (nft-mint? Megapont-Ape-Club next-id new-owner) success_ (let ((current-balance (get-balance new-owner)))
        (try! (pay u23750000 WALLET_1))
        (try! (pay u22500000 WALLET_2))
        (try! (pay u2500000 WALLET_3))
        (try! (pay u1250000 WALLET_4))
        (var-set last-id next-id)
        (map-set token-count new-owner (+ current-balance u1))
        (ok true)) error (err (* error u10000)))))

(define-private (is-sender-owner (id uint))
  (let ((owner (unwrap! (nft-get-owner? Megapont-Ape-Club id) false)))
    (or (is-eq tx-sender owner) (is-eq contract-caller owner))))

(define-read-only (get-listing-in-ustx (id uint))
  (map-get? market id))

(define-public (list-in-ustx (id uint) (price uint) (comm <CommissionTrait>))
  (let ((listing (tuple (price price) (commission (contract-of comm)))))
    (asserts! (is-sender-owner id) ERR_NOT_AUTHORIZED)
    (map-set market id listing)
    (print (merge listing (tuple (a "list-in-ustx") (id id))))
    (ok true)))

(define-public (unlist-in-ustx (id uint))
  (begin
    (asserts! (is-sender-owner id) ERR_NOT_AUTHORIZED)
    (map-delete market id)
    (print (tuple (a "unlist-in-ustx") (id id)))
    (ok true)))

(define-public (buy-in-ustx (id uint) (comm <CommissionTrait>))
  (let ((owner (unwrap! (nft-get-owner? Megapont-Ape-Club id) ERR_NOT_FOUND)))
    (let ((listing (unwrap! (map-get? market id) ERR_LISTING)))
      (let ((price (get price listing)))
        (asserts! (is-eq (contract-of comm) (get commission listing)) ERR_WRONG_COMMISSION)
        (try! (pay price owner))
        (try! (contract-call? comm pay id price))
        (try! (trnsfr id owner tx-sender))
        (map-delete market id)
        (print (tuple (a "buy-in-ustx") (id id)))
        (ok true)))))

(define-public (set-base-uri (new-base-uri (string-ascii 80)))
  (begin
    (asserts! (is-eq tx-sender CONTRACT_OWNER) ERR_NOT_AUTHORIZED)
    (asserts! (not (var-get metadata-frozen)) ERR_METADATA_FROZEN)
    (var-set base-uri new-base-uri)
    (ok true)))

(define-public (freeze-metadata)
  (begin
    (asserts! (is-eq tx-sender CONTRACT_OWNER) ERR_NOT_AUTHORIZED)
    (var-set metadata-frozen true)
    (ok true)))

(define-private (called-from-mint)
  (let ((the-mint (unwrap! (map-get? mint-address true) false)))
    (is-eq contract-caller the-mint)))

(define-public (set-mint-address)
  (let ((the-mint (map-get? mint-address true)))
    (asserts! (and (is-none the-mint) (map-insert mint-address true tx-sender)) ERR_MINT_ALREADY_SET)
    (ok tx-sender)))


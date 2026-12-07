(define-constant ERR_INVALID_AMOUNT (err u4001))

(define-constant ERR_UNKNOWN_ANNOUNCEMENT (err u4002))

(define-constant ERR_ADDRESS_ANNOUNCED (err u4003))

(define-constant ERR_DEPOSIT_NOT_SWEPT (err u4004))

(define-constant ERR_DEPOSIT_MISDIRECTED (err u4005))

(define-constant ERR_DEPOSIT_CREDITED (err u4007))

(define-constant ERR_ANNOUNCEMENT_LIVE (err u4008))

(define-constant ERR_UNKNOWN_WITHDRAWAL (err u4009))

(define-constant ERR_WITHDRAWAL_PENDING (err u4010))

(define-constant ERR_UNKNOWN_COMMITMENT (err u4012))

(define-constant ERR_COMMITMENT_EXISTS (err u4013))

(define-constant ERR_REVEAL_TOO_SOON (err u4014))

(define-constant ERR_UNSUPPORTED_ADDRESS (err u4015))

(define-constant ERR_TXID_MISMATCH (err u4016))

(define-constant ERR_MALFORMED_TX (err u4017))

(define-constant ERR_INPUT_COUNT (err u4018))

(define-constant ERR_PARENT_MISMATCH (err u4019))

(define-constant ERR_FOREIGN_INPUT (err u4020))

(define-constant ERR_ANNOUNCED_TOO_LATE (err u4021))

(define-constant ERR_UNPROVABLE_ADDRESS (err u4022))

(define-constant ERR_WRONG_KEY (err u4023))

(define-constant ERR_BAD_SIGNATURE (err u4024))

(define-constant CHECK_OK u0)

(define-constant CHECK_MALFORMED u4017)

(define-constant CHECK_PARENT u4019)

(define-constant CHECK_FOREIGN u4020)

(define-constant ANNOUNCE_TTL u1000)

(define-constant COMMIT_TTL u36)

(define-constant REVEAL_DELAY u2)

(define-constant HEX_DIGITS 0x30313233343536373839616263646566)

(define-constant BTC_SIGNED_MESSAGE 0x18426974636f696e205369676e6564204d6573736167653a0a)

(define-constant CLAIM_PREFIX 0x66617374706f6f6c20626f6e64206164647265737320636c61696d3a20)

(define-constant CLAIM_LENGTH 0x45)

(define-constant MAX_INPUTS u8)

(define-constant INPUT_SLOTS 0x0000000000000000)

(define-constant INPUT_INDEXES (list u0 u1 u2 u3 u4 u5 u6 u7))

(define-map commitments { member: principal, digest: (buff 32) } { sats: uint, ustx: uint, committed-at-height: uint })

(define-map announcements (buff 34) { member: principal, sats: uint, ustx: uint, announced-at-height: uint })

(define-map credited { txid: (buff 32), vout-index: uint } { member: principal, sats: uint })

(define-map withdrawals uint { member: principal, sats: uint })

(define-private (read-le (tx (buff 65536)) (at uint) (size uint))
  (buff-to-uint-le (unwrap-panic (as-max-len? (default-to 0x00 (slice? tx at (+ at size))) u16))))

(define-private (read-varint (tx (buff 65536)) (at uint))
  (let ((marker (read-le tx at u1)))
    (if (< marker u253)
      { value: marker, next: (+ at u1) }
      (if (is-eq marker u253)
        { value: (read-le tx (+ at u1) u2), next: (+ at u3) }
        (if (is-eq marker u254)
          { value: (read-le tx (+ at u1) u4), next: (+ at u5) }
          { value: (read-le tx (+ at u1) u8), next: (+ at u9) })))))

(define-private (input-end (tx (buff 65536)) (at uint))
  (let ((script (read-varint tx (+ at u36))))
    (+ (get next script) (get value script) u4)))

(define-private (read-input (slot_ (buff 1)) (state { tx: (buff 65536), cursor: uint, left: uint, inputs: (list 8 { txid: (buff 32), index: uint }) }))
  (if (is-eq (get left state) u0)
    state
    (let ((raw-tx (get tx state))
          (at (get cursor state)))
      (merge state { cursor: (input-end raw-tx at), left: (- (get left state) u1), inputs: (default-to (get inputs state) (as-max-len? (append (get inputs state) { txid: (unwrap-panic (as-max-len? (default-to 0x (slice? raw-tx at (+ at u32))) u32)), index: (read-le raw-tx (+ at u32) u4) }) u8)) }))))

(define-private (parse-inputs (tx (buff 65536)))
  (let ((at (if (and (is-eq (read-le tx u4 u1) u0) (is-eq (read-le tx u5 u1) u1))
          u6
          u4))
        (count (read-varint tx at)))
    (if (or (is-eq (get value count) u0) (> (get value count) MAX_INPUTS))
      none
      (some (get inputs (fold read-input INPUT_SLOTS { tx: tx, cursor: (get next count), left: (get value count), inputs: (list) }))))))

(define-private (check-input (position uint) (state { inputs: (list 8 { txid: (buff 32), index: uint }), parents: (list 8 (buff 65536)), script: (buff 34), error: uint }))
  (match (element-at? (get inputs state) position)
    input
    (if (not (is-eq (get error state) CHECK_OK))
      state
      (match (get-bitcoin-tx-output? (default-to 0x (element-at? (get parents state) position)) (get index input))
        output
        (if (not (is-eq (get txid output) (get txid input)))
          (merge state { error: CHECK_PARENT })
          (if (is-eq (get script output) (get script state))
            state
            (merge state { error: CHECK_FOREIGN })))
        parse-error_
        (merge state { error: CHECK_MALFORMED })))
    state))

(define-private (prepend-byte (byte (buff 1)) (acc (buff 32)))
  (unwrap-panic (as-max-len? (concat byte acc) u32)))

(define-private (reverse-32 (input (buff 32)))
  (fold prepend-byte input 0x))

(define-read-only (get-deposit-address)
  .bond-treasury-1)

(define-read-only (get-address-script (address { version: (buff 1), hashbytes: (buff 32) }))
  (let ((version (get version address))
        (hash (get hashbytes address))
        (short (is-eq (len hash) u20))
        (long (is-eq (len hash) u32)))
    (if (and (is-eq version 0x00) short)
      (as-max-len? (concat 0x76a914 hash 0x88ac) u34)
      (if (and (or (is-eq version 0x01) (is-eq version 0x02) (is-eq version 0x03)) short)
        (as-max-len? (concat 0xa914 hash 0x87) u34)
        (if (and (is-eq version 0x04) short)
          (some (concat 0x0014 hash))
          (if (and (is-eq version 0x05) long)
            (some (concat 0x0020 hash))
            (if (and (is-eq version 0x06) long)
              (some (concat 0x5120 hash))
              none)))))))

(define-read-only (get-address-digest (address { version: (buff 1), hashbytes: (buff 32) }) (salt (buff 32)))
  (match (get-address-script address) script (some (sha256 (unwrap-panic (to-consensus-buff? { script: script, salt: salt })))) none))

(define-private (hex-digit (nibble uint))
  (unwrap-panic (element-at? HEX_DIGITS nibble)))

(define-private (hex-byte (byte (buff 1)) (acc (buff 40)))
  (let ((value (buff-to-uint-be byte)))
    (unwrap-panic (as-max-len? (concat (concat acc (hex-digit (/ value u16))) (hex-digit (mod value u16))) u40))))

(define-read-only (get-address-claim-message (member principal))
  (concat CLAIM_PREFIX (fold hex-byte (hash160 (unwrap-panic (to-consensus-buff? { contract: current-contract, member: member }))) 0x)))

(define-read-only (get-address-claim-digest (member principal))
  (sha256 (sha256 (concat (concat BTC_SIGNED_MESSAGE CLAIM_LENGTH) (get-address-claim-message member)))))

(define-read-only (is-provable-address (address { version: (buff 1), hashbytes: (buff 32) }))
  (and (or (is-eq (get version address) 0x00) (is-eq (get version address) 0x02) (is-eq (get version address) 0x04)) (is-eq (len (get hashbytes address)) u20)))

(define-private (address-matches-key (address { version: (buff 1), hashbytes: (buff 32) }) (public-key (buff 33)))
  (let ((version (get version address))
        (hash (get hashbytes address))
        (keyhash (hash160 public-key)))
    (if (is-eq version 0x00)
      (or (is-eq hash keyhash) (is-eq hash (hash160 (unwrap! (secp256k1-decompress? public-key) false))))
      (if (is-eq version 0x02)
        (is-eq hash (hash160 (concat 0x0014 keyhash)))
        (and (is-eq version 0x04) (is-eq hash keyhash))))))

(define-read-only (get-commitment (member principal) (digest (buff 32)))
  (map-get? commitments { member: member, digest: digest }))

(define-read-only (get-announcement (address { version: (buff 1), hashbytes: (buff 32) }))
  (match (get-address-script address) script (map-get? announcements script) none))

(define-read-only (get-announcement-by-script (script (buff 34)))
  (map-get? announcements script))

(define-read-only (get-credited-deposit (txid (buff 32)) (vout-index uint))
  (map-get? credited { txid: txid, vout-index: vout-index }))

(define-read-only (get-withdrawal (request-id uint))
  (map-get? withdrawals request-id))

(define-read-only (get-swept-deposit (txid (buff 32)) (vout-index uint))
  (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry get-completed-deposit txid vout-index))

(define-read-only (get-required-ustx (sats uint))
  (contract-call? .esbee-dao-bond-staker-1 get-required-ustx sats))

(define-read-only (get-txid (tx (buff 65536)))
  (match (get-bitcoin-tx-output? tx u0) output (ok (reverse-32 (get txid output))) parse-error_ ERR_MALFORMED_TX))

(define-read-only (get-funding-script (tx (buff 65536)) (parents (list 8 (buff 65536))))
  (let ((inputs (unwrap! (parse-inputs tx) ERR_MALFORMED_TX)))
    (asserts! (is-eq (len inputs) (len parents)) ERR_INPUT_COUNT)
    (let ((first (unwrap! (element-at? inputs u0) ERR_INPUT_COUNT))
          (parent (unwrap! (element-at? parents u0) ERR_INPUT_COUNT))
          (funding (unwrap! (get-bitcoin-tx-output? parent (get index first)) ERR_MALFORMED_TX)))
      (asserts! (is-eq (get txid funding) (get txid first)) ERR_PARENT_MISMATCH)
      (let ((script (unwrap! (as-max-len? (get script funding) u34) ERR_UNSUPPORTED_ADDRESS))
            (checked (fold check-input INPUT_INDEXES { inputs: inputs, parents: parents, script: script, error: CHECK_OK })))
        (asserts! (not (is-eq (get error checked) CHECK_MALFORMED)) ERR_MALFORMED_TX)
        (asserts! (not (is-eq (get error checked) CHECK_PARENT)) ERR_PARENT_MISMATCH)
        (asserts! (not (is-eq (get error checked) CHECK_FOREIGN)) ERR_FOREIGN_INPUT)
        (ok script)))))

(define-public (commit-btc-address (digest (buff 32)) (sats uint))
  (let ((member tx-sender)
        (ustx (try! (contract-call? .esbee-dao-bond-staker-1 reserve-bridged-deposit member sats))))
    (asserts! (> sats u0) ERR_INVALID_AMOUNT)
    (asserts! (map-insert commitments { member: member, digest: digest } { sats: sats, ustx: ustx, committed-at-height: burn-block-height }) ERR_COMMITMENT_EXISTS)
    (try! (stx-transfer? ustx member current-contract))
    (let ((result { member: member, digest: digest, sats: sats, ustx: ustx, revealable-from: (+ burn-block-height REVEAL_DELAY), cancellable-from: (+ burn-block-height COMMIT_TTL) }))
      (print (merge result { topic: "commit-btc-address" }))
      (ok result))))

(define-public (reveal-btc-address (address { version: (buff 1), hashbytes: (buff 32) }) (salt (buff 32)))
  (let ((member tx-sender)
        (script (unwrap! (get-address-script address) ERR_UNSUPPORTED_ADDRESS))
        (digest (unwrap! (get-address-digest address salt) ERR_UNSUPPORTED_ADDRESS))
        (commitment (unwrap! (map-get? commitments { member: member, digest: digest }) ERR_UNKNOWN_COMMITMENT))
        (sats (get sats commitment))
        (ustx (get ustx commitment)))
    (asserts! (>= burn-block-height (+ (get committed-at-height commitment) REVEAL_DELAY)) ERR_REVEAL_TOO_SOON)
    (asserts! (map-insert announcements script { member: member, sats: sats, ustx: ustx, announced-at-height: burn-block-height }) ERR_ADDRESS_ANNOUNCED)
    (map-delete commitments { member: member, digest: digest })
    (let ((result { member: member, address: address, script: script, sats: sats, ustx: ustx, deposit-to: (get-deposit-address), cancellable-from: (+ burn-block-height ANNOUNCE_TTL) }))
      (print (merge result { topic: "reveal-btc-address" }))
      (ok result))))

(define-public (claim-btc-address (address { version: (buff 1), hashbytes: (buff 32) }) (public-key (buff 33)) (signature (buff 65)) (sats uint))
  (let ((member tx-sender)
        (script (unwrap! (get-address-script address) ERR_UNSUPPORTED_ADDRESS))
        (ustx (try! (contract-call? .esbee-dao-bond-staker-1 reserve-bridged-deposit member sats))))
    (asserts! (> sats u0) ERR_INVALID_AMOUNT)
    (asserts! (is-provable-address address) ERR_UNPROVABLE_ADDRESS)
    (asserts! (address-matches-key address public-key) ERR_WRONG_KEY)
    (asserts! (secp256k1-verify (get-address-claim-digest member) signature public-key) ERR_BAD_SIGNATURE)
    (asserts! (map-insert announcements script { member: member, sats: sats, ustx: ustx, announced-at-height: burn-block-height }) ERR_ADDRESS_ANNOUNCED)
    (try! (stx-transfer? ustx member current-contract))
    (let ((result { member: member, address: address, script: script, sats: sats, ustx: ustx, deposit-to: (get-deposit-address), cancellable-from: (+ burn-block-height ANNOUNCE_TTL) }))
      (print (merge result { topic: "claim-btc-address" }))
      (ok result))))

(define-public (cancel-btc-commitment (member principal) (digest (buff 32)))
  (let ((commitment (unwrap! (map-get? commitments { member: member, digest: digest }) ERR_UNKNOWN_COMMITMENT))
        (ustx (get ustx commitment)))
    (asserts! (or (is-eq tx-sender member) (>= burn-block-height (+ (get committed-at-height commitment) COMMIT_TTL))) ERR_ANNOUNCEMENT_LIVE)
    (map-delete commitments { member: member, digest: digest })
    (try! (contract-call? .esbee-dao-bond-staker-1 abandon-bridged-deposit (get sats commitment)))
    (try! (as-contract? ((with-stx ustx)) (try! (stx-transfer? ustx tx-sender member))))
    (let ((result { member: member, digest: digest, sats: (get sats commitment), ustx: ustx }))
      (print (merge result { topic: "cancel-btc-commitment" }))
      (ok result))))

(define-public (complete-btc-deposit (txid (buff 32)) (vout-index uint) (tx (buff 65536)) (parents (list 8 (buff 65536))))
  (let ((swept (unwrap! (get-swept-deposit txid vout-index) ERR_DEPOSIT_NOT_SWEPT)))
    (asserts! (is-eq (try! (get-txid tx)) txid) ERR_TXID_MISMATCH)
    (let ((script (try! (get-funding-script tx parents)))
          (claim (unwrap! (map-get? announcements script) ERR_UNKNOWN_ANNOUNCEMENT))
          (member (get member claim))
          (announced (get sats claim))
          (ustx (get ustx claim))
          (credit (if (< (get amount swept) announced)
            (get amount swept)
            announced)))
      (asserts! (is-eq (get recipient swept) (get-deposit-address)) ERR_DEPOSIT_MISDIRECTED)
      (asserts! (< (get announced-at-height claim) (get sweep-burn-height swept)) ERR_ANNOUNCED_TOO_LATE)
      (asserts! (> (get amount swept) u0) ERR_INVALID_AMOUNT)
      (asserts! (map-insert credited { txid: txid, vout-index: vout-index } { member: member, sats: credit }) ERR_DEPOSIT_CREDITED)
      (map-delete announcements script)
      (if (< credit announced)
        (begin
          (try! (contract-call? .esbee-dao-bond-staker-1 abandon-bridged-deposit (- announced credit)))
          true)
        true)
      (try! (as-contract? ((with-stx ustx)) (try! (stx-transfer? ustx tx-sender .esbee-dao-bond-staker-1))))
      (try! (contract-call? .esbee-dao-bond-staker-1 credit-bridged-deposit member credit ustx))
      (let ((result { member: member, txid: txid, vout-index: vout-index, script: script, sats: credit, announced-sats: announced, ustx: ustx, swept-sats: (get amount swept) }))
        (print (merge result { topic: "complete-btc-deposit" }))
        (ok result)))))

(define-public (cancel-btc-deposit (address { version: (buff 1), hashbytes: (buff 32) }))
  (let ((script (unwrap! (get-address-script address) ERR_UNSUPPORTED_ADDRESS))
        (claim (unwrap! (map-get? announcements script) ERR_UNKNOWN_ANNOUNCEMENT))
        (member (get member claim))
        (ustx (get ustx claim)))
    (asserts! (or (is-eq tx-sender member) (>= burn-block-height (+ (get announced-at-height claim) ANNOUNCE_TTL))) ERR_ANNOUNCEMENT_LIVE)
    (map-delete announcements script)
    (try! (contract-call? .esbee-dao-bond-staker-1 abandon-bridged-deposit (get sats claim)))
    (try! (as-contract? ((with-stx ustx)) (try! (stx-transfer? ustx tx-sender member))))
    (let ((result { member: member, address: address, script: script, sats: (get sats claim), ustx: ustx }))
      (print (merge result { topic: "cancel-btc-deposit" }))
      (ok result))))

(define-public (claim-principal-to-btc (recipient { version: (buff 1), hashbytes: (buff 32) }) (max-fee uint))
  (let ((member tx-sender)
        (locked (try! (contract-call? .esbee-dao-bond-staker-1 debit-released-for-bridge member max-fee)))
        (request-id (try! (contract-call? .bond-treasury-1 request-btc-withdrawal (- locked max-fee) recipient max-fee))))
    (map-set withdrawals request-id { member: member, sats: locked })
    (let ((result { member: member, request-id: request-id, sats: locked, amount: (- locked max-fee), max-fee: max-fee, recipient: recipient }))
      (print (merge result { topic: "claim-principal-to-btc" }))
      (ok result))))

(define-public (reclaim-btc-withdrawal (request-id uint))
  (let ((request (unwrap! (get-withdrawal request-id) ERR_UNKNOWN_WITHDRAWAL))
        (bridged (unwrap! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-registry get-withdrawal-request request-id) ERR_UNKNOWN_WITHDRAWAL))
        (accepted (unwrap! (get status bridged) ERR_WITHDRAWAL_PENDING))
        (member (get member request))
        (sats (get sats request)))
    (map-delete withdrawals request-id)
    (try! (contract-call? .esbee-dao-bond-staker-1 settle-bridge-withdrawal member sats accepted))
    (let ((result { member: member, request-id: request-id, sats: sats, accepted: accepted }))
      (print (merge result { topic: "reclaim-btc-withdrawal" }))
      (ok result))))


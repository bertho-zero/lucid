(use-trait SignerManagerTrait 'SP000000000000000000002Q6VF78.pox-5.signer-manager-trait)

(define-constant ERR_UNAUTHORIZED (err u2000))

(define-constant ERR_ALREADY_INITIALIZED (err u2001))

(define-constant ERR_NOT_INITIALIZED (err u2002))

(define-constant ERR_BOND_NOT_FOUND (err u2003))

(define-constant ERR_NOT_ALLOWLISTED (err u2004))

(define-constant ERR_ALLOCATION_EXCEEDED (err u2005))

(define-constant ERR_NOT_STAKED (err u2007))

(define-constant ERR_TOO_EARLY (err u2008))

(define-constant ERR_TOO_LATE (err u2009))

(define-constant ERR_NOTHING_DEPOSITED (err u2010))

(define-constant ERR_INVALID_SIGNER_MANAGER (err u2011))

(define-constant ERR_ALREADY_UNSTAKED (err u2012))

(define-constant ERR_POSITION_ACTIVE (err u2013))

(define-constant ERR_NOTHING_TO_CLAIM (err u2014))

(define-constant ERR_INVALID_AMOUNT (err u2016))

(define-constant ERR_SIGNER_NOT_REGISTERED (err u2017))

(define-constant ERR_NO_BOND_BOUND (err u2018))

(define-constant ERR_BOND_ALREADY_BOUND (err u2019))

(define-constant ERR_INVALID_BOND_INDEX (err u2020))

(define-constant ERR_INSUFFICIENT_STX (err u2021))

(define-constant ERR_NOT_EXITING (err u2022))

(define-constant ERR_ALREADY_EXITING (err u2023))

(define-constant ERR_UNKNOWN_EPOCH (err u2024))

(define-constant ERR_QUEUE_PENDING (err u2025))

(define-constant ERR_SIGNER_NOT_TRUSTED (err u2026))

(define-constant ERR_ALREADY_TRUSTED (err u2027))

(define-constant ERR_NOT_A_CONTRACT (err u2028))

(define-constant ERR_PRINCIPAL_IN_TRANSIT (err u2030))

(define-constant ERR_REWARDS_PENDING (err u2031))

(define-constant BOND_LENGTH_CYCLES u12)

(define-constant NEXT_BOND_OFFSET u6)

(define-constant BIND_NOTICE u576)

(define-constant BOND_SEARCH (list u0 u1 u2 u3 u4 u5 u6 u7 u8 u9 u10 u11))

(define-constant MAX_SKIP u100)

(define-constant STAKE_WINDOW u288)

(define-constant USTX_ROUNDING_SLACK u2)

(define-constant PRECISION u1000000000000)

(define-constant CATCHUP_STEPS (list u0 u1 u2 u3 u4 u5 u6 u7 u8 u9))

(define-constant DEPLOYER tx-sender)

(define-data-var initialized bool false)

(define-map operators principal bool)

(define-data-var signer-manager principal tx-sender)

(define-map trusted-signers (buff 32) uint)

(define-data-var bond-bound bool false)

(define-data-var bound-at-height uint u0)

(define-data-var pending-bond-index uint u0)

(define-data-var pending-max-sats uint u0)

(define-data-var pending-stx-value-ratio uint u0)

(define-data-var pending-min-ustx-ratio uint u0)

(define-data-var pending-start-height uint u0)

(define-data-var pending-unlock-height uint u0)

(define-data-var min-bond-index uint u0)

(define-map epochs uint { bond-index: uint, first-reward-cycle: uint, unlock-burn-height: uint, staked-at-height: uint, eligible-sats: uint, total-shares: uint, staked-sats: uint, staked-ustx: uint, reward-index: uint, credited: uint, credit-offset: uint })

(define-data-var epoch-count uint u0)

(define-data-var finished bool false)

(define-data-var queued-sats uint u0)

(define-data-var queued-ustx uint u0)

(define-data-var bonded-sats uint u0)

(define-data-var bonded-ustx uint u0)

(define-data-var exiting-sats uint u0)

(define-data-var exiting-ustx uint u0)

(define-data-var released-sats uint u0)

(define-data-var released-ustx uint u0)

(define-data-var principal-in-transit uint u0)

(define-data-var announced-sats uint u0)

(define-data-var withdrawing-sats uint u0)

(define-data-var total-credited uint u0)

(define-data-var total-paid uint u0)

(define-map members principal { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) })

(define-read-only (get-config)
  { initialized: (var-get initialized), signer-manager: (var-get signer-manager), epoch-count: (var-get epoch-count), finished: (var-get finished), min-bond-index: (var-get min-bond-index) })

(define-read-only (is-operator (who principal))
  (default-to false (map-get? operators who)))

(define-read-only (get-signer-manager-hash (manager principal))
  (contract-hash? manager))

(define-read-only (get-trusted-signer (code-hash (buff 32)))
  (map-get? trusted-signers code-hash))

(define-read-only (can-use-signer-manager (manager principal))
  (match (contract-hash? manager) code-hash (match (map-get? trusted-signers code-hash) trusted-at (> (var-get epoch-count) trusted-at) false) error_ false))

(define-read-only (get-bound-bond)
  { bound: (var-get bond-bound), bond-index: (var-get pending-bond-index), max-sats: (var-get pending-max-sats), stx-value-ratio: (var-get pending-stx-value-ratio), min-ustx-ratio: (var-get pending-min-ustx-ratio), start-height: (var-get pending-start-height), unlock-burn-height: (var-get pending-unlock-height), stake-opens-at: (stake-window-start), stake-closes-at: (stake-window-end), stakeable: (can-still-stake), bound-at-height: (var-get bound-at-height), notice-ends-at: (+ (var-get bound-at-height) BIND_NOTICE) })

(define-read-only (get-pool)
  { queued-sats: (var-get queued-sats), queued-ustx: (var-get queued-ustx), bonded-sats: (var-get bonded-sats), bonded-ustx: (var-get bonded-ustx), exiting-sats: (var-get exiting-sats), exiting-ustx: (var-get exiting-ustx), released-sats: (var-get released-sats), released-ustx: (var-get released-ustx), announced-sats: (var-get announced-sats), withdrawing-sats: (var-get withdrawing-sats), total-credited: (var-get total-credited), total-paid: (var-get total-paid), unclaimed-rewards: (get-unclaimed-rewards) })

(define-read-only (get-epoch (epoch uint))
  (map-get? epochs epoch))

(define-read-only (get-live-epoch)
  (if (is-eq (var-get epoch-count) u0)
    none
    (map-get? epochs (- (var-get epoch-count) u1))))

(define-read-only (get-member (member principal))
  (map-get? members member))

(define-read-only (get-stake-preview)
  (let ((eligible (+ (- (var-get bonded-sats) (var-get exiting-sats)) (var-get queued-sats)))
        (ustx (+ (- (var-get bonded-ustx) (var-get exiting-ustx)) (var-get queued-ustx)))
        (required (get-required-ustx eligible))
        (allocation (var-get pending-max-sats))
        (affordable (get-sats-for-ustx ustx))
        (fits-allocation (if (< eligible allocation)
          eligible
          allocation))
        (sats (if (< fits-allocation affordable)
          fits-allocation
          affordable)))
    { eligible-sats: eligible, sats: sats, ustx: ustx, required-ustx: required, short-ustx: (if (> required ustx)
        (- required ustx)
        u0), scaled: (< sats eligible), stx-limited: (< affordable fits-allocation), allocation-limited: (< allocation eligible) }))

(define-read-only (get-required-ustx (sats uint))
  (ceil-div (* (ceil-div (* (var-get pending-stx-value-ratio) sats) u100) (var-get pending-min-ustx-ratio)) u10000))

(define-read-only (get-sats-for-ustx (ustx uint))
  (let ((per-million (* (var-get pending-stx-value-ratio) (var-get pending-min-ustx-ratio))))
    (if (is-eq per-million u0)
      u0
      (let ((exact (/ (* ustx u1000000) per-million)))
        (if (<= (get-required-ustx exact) ustx)
          exact
          (if (<= ustx USTX_ROUNDING_SLACK)
            u0
            (/ (* (- ustx USTX_ROUNDING_SLACK) u1000000) per-million)))))))

(define-read-only (get-treasury-balance)
  (contract-call? .bond-treasury-1 get-balance))

(define-private (get-sbtc-balance)
  (unwrap-panic (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token get-balance current-contract)))

(define-read-only (get-unclaimed-rewards)
  (- (var-get total-credited) (var-get total-paid)))

(define-read-only (get-unrecognized-rewards)
  (let ((balance (get-sbtc-balance))
        (recognized (+ (get-unclaimed-rewards) (var-get principal-in-transit))))
    (if (> balance recognized)
      (- balance recognized)
      u0)))

(define-read-only (get-prepare-length)
  (get prepare-cycle-length (unwrap-panic (contract-call? 'SP000000000000000000002Q6VF78.pox-5 get-pox-info))))

(define-read-only (stake-window-end-of (start uint))
  (let ((prepare (get-prepare-length)))
    (if (> start prepare)
      (- start prepare)
      u0)))

(define-read-only (stake-window-start-of (start uint))
  (let ((closes (stake-window-end-of start)))
    (if (> closes STAKE_WINDOW)
      (- closes STAKE_WINDOW)
      u0)))

(define-read-only (stake-window-start)
  (stake-window-start-of (var-get pending-start-height)))

(define-read-only (stake-window-end)
  (stake-window-end-of (var-get pending-start-height)))

(define-read-only (can-still-stake)
  (and (var-get bond-bound) (< burn-block-height (stake-window-end))))

(define-read-only (is-epoch-ended (epoch uint))
  (is-some (map-get? epochs (+ epoch u1))))

(define-read-only (is-epoch-settled (epoch uint))
  (match (map-get? epochs (+ epoch u1)) next (>= burn-block-height (contract-call? 'SP000000000000000000002Q6VF78.pox-5 distribution-cycle-to-burn-height (+ (* (get first-reward-cycle next) u2) u1))) false))

(define-read-only (get-reward-epoch)
  (let ((count (var-get epoch-count)))
    (if (is-eq count u0)
      none
      (if (and (> count u1) (not (is-epoch-settled (- count u2))))
        (some (- count u2))
        (some (- count u1))))))

(define-read-only (get-committing-sats)
  (+ (get eligible-sats (get-stake-preview)) (var-get announced-sats)))

(define-read-only (get-unattributed-principal)
  (let ((balance (get-treasury-balance))
        (accounted (+ (var-get queued-sats) (var-get released-sats) (var-get withdrawing-sats))))
    (if (> balance accounted)
      (- balance accounted)
      u0)))

(define-read-only (ceil-div (numerator uint) (denominator uint))
  (if (is-eq denominator u0)
    u0
    (/ (+ numerator (- denominator u1)) denominator)))

(define-read-only (scale-into-epoch (amount uint) (epoch uint))
  (match (map-get? epochs epoch)
    record
    (if (or (is-eq (get eligible-sats record) u0) (>= (get staked-sats record) (get eligible-sats record)))
      amount
      (/ (* amount (get staked-sats record)) (get eligible-sats record)))
    amount))

(define-read-only (scale-released-from-epoch (amount uint) (epoch uint))
  (match (map-get? epochs epoch)
    record
    (if (or (is-eq (get eligible-sats record) u0) (>= (get staked-sats record) (get eligible-sats record)))
      u0
      (/ (* amount (- (get eligible-sats record) (get staked-sats record))) (get eligible-sats record)))
    u0))

(define-read-only (get-settled-member (member principal))
  (match (map-get? members member) record (some (settle record)) none))

(define-read-only (get-claimable-rewards (member principal))
  (match (map-get? members member) record (get pending (settle record)) u0))

(define-read-only (get-claimable-principal (member principal))
  (match (map-get? members member)
    stored
    (let ((record (settle stored)))
      { released-sats: (get released-sats record), released-ustx: (get released-ustx record), queued-sats: (get queued-sats record), queued-ustx: (get queued-ustx record) })
    { released-sats: u0, released-ustx: u0, queued-sats: u0, queued-ustx: u0 }))

(define-read-only (get-early-unstake-preview (member principal))
  (match (map-get? members member)
    stored
    (let ((record (settle stored))
          (at-risk (match (get-live-epoch)
            live
            (let ((live-shares (get total-shares live)))
              (if (and (is-eq (get-reward-epoch) (some (- (var-get epoch-count) u1))) (> live-shares u0))
                (/ (* (get-unrecognized-rewards) (get shares record)) live-shares)
                u0))
            u0)))
      { sats: (get bonded-sats record), ustx-at-roll: (get bonded-ustx record), banked-rewards: (get pending record), at-risk-rewards: at-risk, sync-first: (match (get-live-epoch) live (and (is-eq (get shares record) (get total-shares live)) (is-eq (get-reward-epoch) (some (- (var-get epoch-count) u1))) (> (get-recognizable-rewards) u0)) false) })
    { sats: u0, ustx-at-roll: u0, banked-rewards: u0, at-risk-rewards: u0, sync-first: false }))

(define-public (initialize (manager principal) (pool-operator principal))
  (begin
    (asserts! (is-eq tx-sender DEPLOYER) ERR_UNAUTHORIZED)
    (asserts! (not (var-get initialized)) ERR_ALREADY_INITIALIZED)
    (asserts! (is-some (contract-call? 'SP000000000000000000002Q6VF78.pox-5 get-signer-info manager)) ERR_SIGNER_NOT_REGISTERED)
    (map-set trusted-signers (unwrap! (contract-hash? manager) ERR_NOT_A_CONTRACT) u0)
    (var-set signer-manager manager)
    (map-set operators pool-operator true)
    (var-set initialized true)
    (print (merge { topic: "initialize" } (get-config)))
    (ok (get-config))))

(define-read-only (bindable-bond (index uint))
  (let ((start (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height index))
        (opens (stake-window-start-of start)))
    (and (is-some (contract-call? 'SP000000000000000000002Q6VF78.pox-5 get-protocol-bond index)) (> (default-to u0 (contract-call? 'SP000000000000000000002Q6VF78.pox-5 get-bond-allowance index current-contract)) u0) (<= (+ burn-block-height BIND_NOTICE) opens))))

(define-read-only (earliest-reachable-bond)
  (let ((first (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height u0))
        (second (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height u1))
        (spacing (if (> second first)
          (- second first)
          u1))
        (deadline (+ (+ burn-block-height BIND_NOTICE STAKE_WINDOW) (get-prepare-length)))
        (by-clock (if (<= deadline first)
          u0
          (ceil-div (- deadline first) spacing)))
        (by-roll (match (get-live-epoch) live (+ (get bond-index live) NEXT_BOND_OFFSET) u0)))
    (if (> by-clock by-roll)
      by-clock
      by-roll)))

(define-read-only (earliest-bindable-bond)
  (let ((reachable (earliest-reachable-bond))
        (by-members (var-get min-bond-index)))
    (if (> reachable by-members)
      reachable
      by-members)))

(define-private (check-bond-candidate (offset uint) (found { from: uint, index: (optional uint) }))
  (if (is-some (get index found))
    found
    (let ((index (+ (get from found) offset)))
      (if (bindable-bond index)
        (merge found { index: (some index) })
        found))))

(define-read-only (find-next-bond)
  (get index (fold check-bond-candidate BOND_SEARCH { from: (earliest-bindable-bond), index: none })))

(define-public (set-next-bond (index uint))
  (begin
    (try! (authorize-operator))
    (asserts! (<= index (+ (earliest-reachable-bond) MAX_SKIP)) ERR_INVALID_BOND_INDEX)
    (var-set min-bond-index index)
    (print { topic: "set-next-bond", index: index })
    (ok index)))

(define-public (bind-next-bond)
  (begin
    (asserts! (var-get initialized) ERR_NOT_INITIALIZED)
    (asserts! (not (var-get finished)) ERR_ALREADY_UNSTAKED)
    (asserts! (not (can-still-stake)) ERR_BOND_ALREADY_BOUND)
    (let ((index (unwrap! (find-next-bond) ERR_BOND_NOT_FOUND))
          (bond (unwrap! (contract-call? 'SP000000000000000000002Q6VF78.pox-5 get-protocol-bond index) ERR_BOND_NOT_FOUND))
          (allowance (unwrap! (contract-call? 'SP000000000000000000002Q6VF78.pox-5 get-bond-allowance index current-contract) ERR_NOT_ALLOWLISTED))
          (start-height (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height index))
          (start-cycle (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-reward-cycle index))
          (unlock-height (contract-call? 'SP000000000000000000002Q6VF78.pox-5 reward-cycle-to-burn-height (+ start-cycle BOND_LENGTH_CYCLES))))
      (asserts! (<= (+ burn-block-height BIND_NOTICE) (stake-window-start-of start-height)) ERR_TOO_LATE)
      (asserts! (match (get-live-epoch) live (>= index (+ (get bond-index live) NEXT_BOND_OFFSET)) true) ERR_INVALID_BOND_INDEX)
      (var-set pending-bond-index index)
      (var-set pending-max-sats allowance)
      (var-set pending-stx-value-ratio (get stx-value-ratio bond))
      (var-set pending-min-ustx-ratio (get min-ustx-ratio bond))
      (var-set pending-start-height start-height)
      (var-set pending-unlock-height unlock-height)
      (var-set bound-at-height burn-block-height)
      (var-set bond-bound true)
      (print (merge { topic: "bind-next-bond" } (get-bound-bond)))
      (ok (get-bound-bond)))))

(define-public (deposit (sats uint))
  (let ((ustx (get-required-ustx sats))
        (record (settle (get-or-create-member tx-sender)))
        (depositor tx-sender))
    (asserts! (var-get bond-bound) ERR_NO_BOND_BOUND)
    (asserts! (< burn-block-height (stake-window-end)) ERR_TOO_LATE)
    (asserts! (> sats u0) ERR_INVALID_AMOUNT)
    (asserts! (<= (+ (get-committing-sats) sats) (var-get pending-max-sats)) ERR_ALLOCATION_EXCEEDED)
    (try! (queue-for-next-bond record depositor sats ustx))
    (let ((result { depositor: depositor, sats: sats, ustx: ustx, queued-epoch: (var-get epoch-count) }))
      (print (merge { topic: "deposit" } result))
      (ok result))))

(define-public (deposit-stx (ustx uint))
  (let ((record (settle (get-or-create-member tx-sender)))
        (depositor tx-sender))
    (asserts! (var-get bond-bound) ERR_NO_BOND_BOUND)
    (asserts! (< burn-block-height (stake-window-end)) ERR_TOO_LATE)
    (asserts! (> ustx u0) ERR_INVALID_AMOUNT)
    (try! (queue-for-next-bond record depositor u0 ustx))
    (let ((result { depositor: depositor, ustx: ustx, queued-epoch: (var-get epoch-count) }))
      (print (merge { topic: "deposit-stx" } result))
      (ok result))))

(define-public (withdraw)
  (let ((record (settle (unwrap! (map-get? members tx-sender) ERR_NOTHING_DEPOSITED)))
        (sats (get queued-sats record))
        (ustx (get queued-ustx record))
        (depositor tx-sender))
    (asserts! (> (+ sats ustx) u0) ERR_NOTHING_DEPOSITED)
    (map-set members depositor (merge record { queued-sats: u0, queued-ustx: u0 }))
    (var-set queued-sats (- (var-get queued-sats) sats))
    (var-set queued-ustx (- (var-get queued-ustx) ustx))
    (try! (pay-principal depositor sats ustx))
    (let ((result { depositor: depositor, sats: sats, ustx: ustx }))
      (print (merge { topic: "withdraw" } result))
      (ok result))))

(define-public (stake (manager <SignerManagerTrait>))
  (let ((preview (get-stake-preview))
        (eligible (get eligible-sats preview))
        (sats (get sats preview))
        (ustx (get ustx preview))
        (index (var-get pending-bond-index))
        (custodied (var-get bonded-sats))
        (epoch (var-get epoch-count))
        (start-cycle (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-reward-cycle index)))
    (asserts! (var-get bond-bound) ERR_NO_BOND_BOUND)
    (asserts! (not (var-get finished)) ERR_ALREADY_UNSTAKED)
    (asserts! (is-eq (contract-of manager) (var-get signer-manager)) ERR_INVALID_SIGNER_MANAGER)
    (asserts! (> eligible u0) ERR_NOTHING_DEPOSITED)
    (asserts! (> sats u0) ERR_INSUFFICIENT_STX)
    (asserts! (>= burn-block-height (stake-window-start)) ERR_TOO_EARLY)
    (asserts! (< burn-block-height (stake-window-end)) ERR_TOO_LATE)
    (asserts! (>= burn-block-height (+ (var-get bound-at-height) BIND_NOTICE)) ERR_TOO_EARLY)
    (if (> sats custodied)
      (begin
        (var-set principal-in-transit (- sats custodied))
        (try! (contract-call? .bond-treasury-1 payout (- sats custodied) current-contract))
        true)
      true)
    (let ((result (try! (as-contract? ((with-ft 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token "sbtc-token" (if (> sats custodied)
                    (- sats custodied)
                    (- custodied sats))) (with-staking ustx) (with-pox)) (let ((registered (try! (contract-call? 'SP000000000000000000002Q6VF78.pox-5 register-for-bond index manager ustx (err sats) none))))
                (if (< sats custodied)
                  (begin
                    (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer (- custodied sats) tx-sender .bond-treasury-1 none))
                    true)
                  true)
                registered)))))
      (var-set principal-in-transit u0)
      (map-set epochs epoch { bond-index: index, first-reward-cycle: start-cycle, unlock-burn-height: (var-get pending-unlock-height), staked-at-height: burn-block-height, eligible-sats: eligible, total-shares: sats, staked-sats: sats, staked-ustx: ustx, reward-index: u0, credited: u0, credit-offset: u0 })
      (var-set epoch-count (+ epoch u1))
      (var-set released-sats (+ (var-get released-sats) (+ (var-get exiting-sats) (- eligible sats))))
      (var-set released-ustx (+ (var-get released-ustx) (var-get exiting-ustx)))
      (var-set exiting-sats u0)
      (var-set exiting-ustx u0)
      (var-set queued-sats u0)
      (var-set queued-ustx u0)
      (var-set bonded-sats sats)
      (var-set bonded-ustx ustx)
      (var-set bond-bound false)
      (print (merge { topic: "stake", epoch: epoch, shares: sats, eligible-sats: eligible, released-sats: (- eligible sats) } result))
      (ok result))))

(define-public (unstake-sbtc (manager <SignerManagerTrait>))
  (let ((live (unwrap! (get-live-epoch) ERR_NOT_STAKED))
        (sats (var-get bonded-sats))
        (ustx (var-get bonded-ustx)))
    (asserts! (not (var-get finished)) ERR_ALREADY_UNSTAKED)
    (asserts! (is-eq (contract-of manager) (var-get signer-manager)) ERR_INVALID_SIGNER_MANAGER)
    (asserts! (>= burn-block-height (get unlock-burn-height live)) ERR_TOO_EARLY)
    (var-set finished true)
    (var-set bond-bound false)
    (var-set released-sats (+ (var-get released-sats) sats))
    (var-set released-ustx (+ (var-get released-ustx) ustx))
    (var-set bonded-sats u0)
    (var-set bonded-ustx u0)
    (var-set exiting-sats u0)
    (var-set exiting-ustx u0)
    (let ((pox (if (> sats u0)
            (some (try! (as-contract? ((with-ft 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token "sbtc-token" sats) (with-pox)) (let ((unstaked (try! (contract-call? 'SP000000000000000000002Q6VF78.pox-5 unstake-sbtc manager sats))))
                    (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer sats tx-sender .bond-treasury-1 none))
                    unstaked))))
            none))
          (result { sats: sats, ustx: ustx, pox: pox }))
      (print (merge { topic: "unstake-sbtc" } result))
      (ok result))))

(define-public (update-bond-registration (manager <SignerManagerTrait>) (old-manager <SignerManagerTrait>))
  (begin
    (try! (authorize-operator))
    (asserts! (is-some (get-live-epoch)) ERR_NOT_STAKED)
    (asserts! (not (var-get finished)) ERR_ALREADY_UNSTAKED)
    (asserts! (is-eq (contract-of old-manager) (var-get signer-manager)) ERR_INVALID_SIGNER_MANAGER)
    (asserts! (can-use-signer-manager (contract-of manager)) ERR_SIGNER_NOT_TRUSTED)
    (var-set signer-manager (contract-of manager))
    (let ((result (try! (as-contract? ((with-pox)) (try! (contract-call? 'SP000000000000000000002Q6VF78.pox-5 update-bond-registration manager old-manager none))))))
      (print (merge { topic: "update-bond-registration" } result))
      (ok result))))

(define-public (update-operator (who principal) (enabled bool))
  (begin
    (try! (authorize-operator))
    (asserts! (not (is-eq tx-sender who)) ERR_UNAUTHORIZED)
    (map-set operators who enabled)
    (print { topic: "update-operator", operator: who, enabled: enabled })
    (ok who)))

(define-public (trust-signer-manager (code-hash (buff 32)))
  (let ((trusted-at (var-get epoch-count)))
    (try! (authorize-operator))
    (asserts! (map-insert trusted-signers code-hash trusted-at) ERR_ALREADY_TRUSTED)
    (let ((result { code-hash: code-hash, trusted-at: trusted-at, usable-from-epoch: (+ trusted-at u1) }))
      (print (merge { topic: "trust-signer-manager" } result))
      (ok result))))

(define-public (distrust-signer-manager (code-hash (buff 32)))
  (begin
    (try! (authorize-operator))
    (asserts! (map-delete trusted-signers code-hash) ERR_SIGNER_NOT_TRUSTED)
    (print { topic: "distrust-signer-manager", code-hash: code-hash })
    (ok true)))

(define-public (request-exit)
  (let ((record (settle (unwrap! (map-get? members tx-sender) ERR_NOTHING_DEPOSITED)))
        (member tx-sender)
        (sats (get bonded-sats record))
        (ustx (get bonded-ustx record))
        (refund-sats (get queued-sats record))
        (refund-ustx (get queued-ustx record))
        (epoch (var-get epoch-count)))
    (asserts! (> epoch u0) ERR_NOT_STAKED)
    (asserts! (not (var-get finished)) ERR_ALREADY_UNSTAKED)
    (asserts! (is-none (get exit-epoch record)) ERR_ALREADY_EXITING)
    (asserts! (> sats u0) ERR_NOTHING_DEPOSITED)
    (map-set members member (merge record { queued-sats: u0, queued-ustx: u0, exit-epoch: (some (- epoch u1)) }))
    (var-set queued-sats (- (var-get queued-sats) refund-sats))
    (var-set queued-ustx (- (var-get queued-ustx) refund-ustx))
    (var-set exiting-sats (+ (var-get exiting-sats) sats))
    (var-set exiting-ustx (+ (var-get exiting-ustx) ustx))
    (try! (pay-principal member refund-sats refund-ustx))
    (let ((result { member: member, sats: sats, ustx: ustx, refunded-sats: refund-sats, refunded-ustx: refund-ustx, exit-epoch: (- epoch u1) }))
      (print (merge { topic: "request-exit" } result))
      (ok result))))

(define-public (cancel-exit)
  (let ((record (settle (unwrap! (map-get? members tx-sender) ERR_NOTHING_DEPOSITED)))
        (member tx-sender)
        (epoch (unwrap! (get exit-epoch record) ERR_NOT_EXITING)))
    (asserts! (> (get bonded-sats record) u0) ERR_NOTHING_DEPOSITED)
    (asserts! (is-eq epoch (- (var-get epoch-count) u1)) ERR_POSITION_ACTIVE)
    (asserts! (not (var-get finished)) ERR_ALREADY_UNSTAKED)
    (map-set members member (merge record { exit-epoch: none }))
    (var-set exiting-sats (- (var-get exiting-sats) (get bonded-sats record)))
    (var-set exiting-ustx (- (var-get exiting-ustx) (get bonded-ustx record)))
    (let ((result { member: member, sats: (get bonded-sats record), ustx: (get bonded-ustx record) }))
      (print (merge { topic: "cancel-exit" } result))
      (ok result))))

(define-public (unstake-sbtc-early (manager <SignerManagerTrait>) (sats uint))
  (begin
    (asserts! (is-eq (contract-of manager) (var-get signer-manager)) ERR_INVALID_SIGNER_MANAGER)
    (let ((booked (try! (apply-early-unstake tx-sender sats)))
          (unstaked (try! (as-contract? ((with-ft 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token "sbtc-token" sats) (with-pox)) (let ((removed (try! (contract-call? 'SP000000000000000000002Q6VF78.pox-5 unstake-sbtc manager sats))))
                (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer sats tx-sender .bond-treasury-1 none))
                removed))))
          (result (merge booked { pox: unstaked })))
      (print (merge { topic: "unstake-sbtc-early" } result))
      (ok result))))

(define-private (apply-early-unstake (member principal) (sats uint))
  (let ((record (settle (unwrap! (map-get? members member) ERR_NOTHING_DEPOSITED)))
        (live (unwrap! (get-live-epoch) ERR_NOT_STAKED))
        (epoch (- (var-get epoch-count) u1))
        (held (get bonded-sats record))
        (leaving-all (is-eq sats held)))
    (asserts! (not (var-get finished)) ERR_ALREADY_UNSTAKED)
    (asserts! (is-none (get exit-epoch record)) ERR_ALREADY_EXITING)
    (asserts! (> held u0) ERR_NOTHING_DEPOSITED)
    (asserts! (> sats u0) ERR_INVALID_AMOUNT)
    (asserts! (and (<= sats held) (<= sats (get shares record)) (<= sats (get total-shares live)) (<= sats (var-get bonded-sats))) ERR_INVALID_AMOUNT)
    (let ((shares-left (- (get total-shares live) sats)))
      (asserts! (not (and (is-eq shares-left u0) (is-eq (get-reward-epoch) (some epoch)) (> (get-recognizable-rewards) u0))) ERR_REWARDS_PENDING)
      (map-set epochs epoch (merge live { total-shares: shares-left, credit-offset: (- (get credited live) (/ (* shares-left (get reward-index live)) PRECISION)) }))
      (map-set members member (merge record { shares: (- (get shares record) sats), bonded-sats: (- held sats), released-sats: (+ (get released-sats record) sats), exit-epoch: (if leaving-all
              (some epoch)
              (get exit-epoch record)) }))
      (var-set bonded-sats (- (var-get bonded-sats) sats))
      (var-set released-sats (+ (var-get released-sats) sats))
      (if leaving-all
        (var-set exiting-ustx (+ (var-get exiting-ustx) (get bonded-ustx record)))
        true)
      (ok { member: member, epoch: epoch, sats: sats, remaining-sats: (- held sats), shares-after: shares-left, ustx-at-roll: (if leaving-all
            (get bonded-ustx record)
            u0), exiting: leaving-all }))))

(define-private (reward-split (record { bond-index: uint, first-reward-cycle: uint, unlock-burn-height: uint, staked-at-height: uint, eligible-sats: uint, total-shares: uint, staked-sats: uint, staked-ustx: uint, reward-index: uint, credited: uint, credit-offset: uint }))
  (let ((shares (get total-shares record))
        (delta (if (> shares u0)
          (/ (* (get-unrecognized-rewards) PRECISION) shares)
          u0))
        (next-index (+ (get reward-index record) delta))
        (credited (+ (/ (* shares next-index) PRECISION) (get credit-offset record))))
    { reward-index: next-index, credited: credited, recognized: (- credited (get credited record)) }))

(define-read-only (get-recognizable-rewards)
  (match (get-reward-epoch) epoch (match (map-get? epochs epoch) record (get recognized (reward-split record)) u0) u0))

(define-public (sync-rewards)
  (let ((epoch (unwrap! (get-reward-epoch) ERR_NOT_STAKED))
        (record (unwrap! (map-get? epochs epoch) ERR_UNKNOWN_EPOCH))
        (split (reward-split record))
        (next-index (get reward-index split))
        (credited (get credited split))
        (recognized (get recognized split)))
    (asserts! (is-eq (var-get principal-in-transit) u0) ERR_PRINCIPAL_IN_TRANSIT)
    (asserts! (> recognized u0) ERR_NOTHING_TO_CLAIM)
    (map-set epochs epoch (merge record { reward-index: next-index, credited: credited }))
    (var-set total-credited (+ (var-get total-credited) recognized))
    (let ((result { epoch: epoch, recognized: recognized, reward-index: next-index }))
      (print (merge { topic: "sync-rewards" } result))
      (ok result))))

(define-public (claim-rewards (member principal))
  (let ((record (settle (unwrap! (map-get? members member) ERR_NOTHING_DEPOSITED)))
        (amount (get pending record)))
    (asserts! (> amount u0) ERR_NOTHING_TO_CLAIM)
    (map-set members member (merge record { pending: u0 }))
    (var-set total-paid (+ (var-get total-paid) amount))
    (try! (as-contract? ((with-ft 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token "sbtc-token" amount)) (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer amount tx-sender member none))))
    (print { topic: "claim-rewards", member: member, amount: amount })
    (ok amount)))

(define-public (claim-principal (member principal))
  (let ((record (settle (unwrap! (map-get? members member) ERR_NOTHING_DEPOSITED)))
        (sats (get released-sats record))
        (ustx (get released-ustx record)))
    (asserts! (> (+ sats ustx) u0) ERR_NOTHING_TO_CLAIM)
    (map-set members member (merge record { released-sats: u0, released-ustx: u0 }))
    (var-set released-sats (- (var-get released-sats) sats))
    (var-set released-ustx (- (var-get released-ustx) ustx))
    (try! (pay-principal member sats ustx))
    (let ((result { member: member, sats: sats, ustx: ustx }))
      (print (merge { topic: "claim-principal" } result))
      (ok result))))

(define-public (settle-member (member principal))
  (let ((record (settle (unwrap! (map-get? members member) ERR_NOTHING_DEPOSITED))))
    (map-set members member record)
    (ok record)))

(define-private (authorize-operator)
  (begin
    (asserts! (is-operator tx-sender) ERR_UNAUTHORIZED)
    (ok true)))

(define-private (authorize-bridge)
  (begin
    (asserts! (is-eq contract-caller .bond-bridge-1) ERR_UNAUTHORIZED)
    (ok true)))

(define-public (reserve-bridged-deposit (member principal) (sats uint))
  (begin
    (try! (authorize-bridge))
    (asserts! (var-get bond-bound) ERR_NO_BOND_BOUND)
    (asserts! (< burn-block-height (stake-window-end)) ERR_TOO_LATE)
    (asserts! (> sats u0) ERR_INVALID_AMOUNT)
    (asserts! (<= (+ (get-committing-sats) sats) (var-get pending-max-sats)) ERR_ALLOCATION_EXCEEDED)
    (asserts! (is-none (get exit-epoch (settle (get-or-create-member member)))) ERR_ALREADY_EXITING)
    (var-set announced-sats (+ (var-get announced-sats) sats))
    (ok (get-required-ustx sats))))

(define-public (abandon-bridged-deposit (sats uint))
  (begin
    (try! (authorize-bridge))
    (var-set announced-sats (- (var-get announced-sats) sats))
    (ok true)))

(define-public (credit-bridged-deposit (member principal) (sats uint) (ustx uint))
  (begin
    (try! (authorize-bridge))
    (var-set announced-sats (- (var-get announced-sats) sats))
    (try! (credit-queue (settle (get-or-create-member member)) member sats ustx))
    (ok true)))

(define-public (debit-released-for-bridge (member principal) (max-fee uint))
  (begin
    (try! (authorize-bridge))
    (let ((record (settle (unwrap! (map-get? members member) ERR_NOTHING_DEPOSITED)))
          (locked (get released-sats record)))
      (asserts! (> locked max-fee) ERR_INVALID_AMOUNT)
      (map-set members member (merge record { released-sats: u0 }))
      (var-set released-sats (- (var-get released-sats) locked))
      (var-set withdrawing-sats (+ (var-get withdrawing-sats) locked))
      (try! (contract-call? .iou-bond-btc-1 lock locked member))
      (ok locked))))

(define-public (settle-bridge-withdrawal (member principal) (sats uint) (accepted bool))
  (begin
    (try! (authorize-bridge))
    (var-set withdrawing-sats (- (var-get withdrawing-sats) sats))
    (if accepted
      (begin
        (try! (contract-call? .iou-bond-btc-1 burn-locked sats member))
        true)
      (let ((record (settle (get-or-create-member member))))
        (map-set members member (merge record { released-sats: (+ (get released-sats record) sats) }))
        (var-set released-sats (+ (var-get released-sats) sats))
        (try! (contract-call? .iou-bond-btc-1 unlock sats member))
        true))
    (ok true)))

(define-public (sweep-unattributed-principal (recipient principal))
  (let ((amount (get-unattributed-principal)))
    (try! (authorize-operator))
    (asserts! (> amount u0) ERR_NOTHING_TO_CLAIM)
    (try! (contract-call? .bond-treasury-1 payout amount recipient))
    (print { topic: "sweep-unattributed-principal", amount: amount, recipient: recipient })
    (ok amount)))

(define-private (get-or-create-member (member principal))
  (default-to { shares: u0, bonded-sats: u0, bonded-ustx: u0, queued-sats: u0, queued-ustx: u0, queued-epoch: u0, released-sats: u0, released-ustx: u0, settled-epoch: (var-get epoch-count), reward-index: u0, pending: u0, tail-epoch: none, tail-shares: u0, tail-index: u0, exit-epoch: none } (map-get? members member)))

(define-private (queue-for-next-bond (record { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }) (depositor principal) (sats uint) (ustx uint))
  (begin
    (if (> sats u0)
      (begin
        (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer sats depositor .bond-treasury-1 none))
        true)
      true)
    (if (> ustx u0)
      (begin
        (try! (stx-transfer? ustx depositor current-contract))
        true)
      true)
    (credit-queue record depositor sats ustx)))

(define-private (credit-queue (record { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }) (member principal) (sats uint) (ustx uint))
  (begin
    (asserts! (is-none (get exit-epoch record)) ERR_ALREADY_EXITING)
    (asserts! (or (is-eq (+ (get queued-sats record) (get queued-ustx record)) u0) (is-eq (get queued-epoch record) (var-get epoch-count))) ERR_QUEUE_PENDING)
    (map-set members member (merge record { queued-sats: (+ (get queued-sats record) sats), queued-ustx: (+ (get queued-ustx record) ustx), queued-epoch: (var-get epoch-count) }))
    (var-set queued-sats (+ (var-get queued-sats) sats))
    (var-set queued-ustx (+ (var-get queued-ustx) ustx))
    (mint-receipts member sats ustx)))

(define-private (pay-principal (recipient principal) (sats uint) (ustx uint))
  (begin
    (try! (burn-receipts recipient sats ustx))
    (if (> sats u0)
      (begin
        (try! (contract-call? .bond-treasury-1 payout sats recipient))
        true)
      true)
    (if (> ustx u0)
      (begin
        (try! (as-contract? ((with-stx ustx)) (try! (stx-transfer? ustx tx-sender recipient))))
        true)
      true)
    (ok true)))

(define-private (mint-receipts (member principal) (sats uint) (ustx uint))
  (begin
    (if (> sats u0)
      (begin
        (try! (contract-call? .iou-bond-btc-1 mint sats member))
        true)
      true)
    (if (> ustx u0)
      (begin
        (try! (contract-call? .iou-bond-stx-1 mint ustx member))
        true)
      true)
    (ok true)))

(define-private (burn-receipts (member principal) (sats uint) (ustx uint))
  (begin
    (if (> sats u0)
      (begin
        (try! (contract-call? .iou-bond-btc-1 burn sats member))
        true)
      true)
    (if (> ustx u0)
      (begin
        (try! (contract-call? .iou-bond-stx-1 burn ustx member))
        true)
      true)
    (ok true)))

(define-read-only (settle (record { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }))
  (release-if-finished (accrue-current (accrue-stash (get record (fold advance-epoch CATCHUP_STEPS { record: (commit-queue (accrue-stash record)), done: false }))))))

(define-private (commit-queue (record { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }))
  (if (and (> (+ (get queued-sats record) (get queued-ustx record)) u0) (<= (get queued-epoch record) (get settled-epoch record)) (< (get queued-epoch record) (var-get epoch-count)))
    (let ((committed (scale-into-epoch (get queued-sats record) (get queued-epoch record)))
          (handed-back (scale-released-from-epoch (get queued-sats record) (get queued-epoch record))))
      (merge record { shares: (+ (get shares record) committed), bonded-sats: (+ (get bonded-sats record) committed), bonded-ustx: (+ (get bonded-ustx record) (get queued-ustx record)), released-sats: (+ (get released-sats record) handed-back), queued-sats: u0, queued-ustx: u0 }))
    record))

(define-private (advance-epoch (step_ uint) (state { record: { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }, done: bool }))
  (let ((record (get record state))
        (epoch (get settled-epoch record)))
    (if (or (get done state) (not (is-epoch-ended epoch)))
      (merge state { done: true })
      (let ((index (default-to u0 (get reward-index (map-get? epochs epoch))))
            (defer (not (is-epoch-settled epoch)))
            (next (+ epoch u1))
            (leaving (is-eq (get exit-epoch record) (some epoch)))
            (joining (is-eq (get queued-epoch record) next))
            (joining-sats (if joining
              (get queued-sats record)
              u0))
            (joining-ustx (if joining
              (get queued-ustx record)
              u0))
            (offered (if leaving
              u0
              (+ (get bonded-sats record) joining-sats)))
            (carried (scale-into-epoch offered next))
            (handed-back (if leaving
              (get bonded-sats record)
              (scale-released-from-epoch offered next))))
        (merge state { record: (merge record { pending: (if defer
                  (get pending record)
                  (+ (get pending record) (/ (* (get shares record) (- index (get reward-index record))) PRECISION))), tail-epoch: (if defer
                  (some epoch)
                  none), tail-shares: (if defer
                  (get shares record)
                  u0), tail-index: (if defer
                  (get reward-index record)
                  u0), reward-index: u0, settled-epoch: next, shares: carried, bonded-sats: carried, bonded-ustx: (if leaving
                  u0
                  (+ (get bonded-ustx record) joining-ustx)), released-sats: (+ (get released-sats record) handed-back), released-ustx: (+ (get released-ustx record) (if leaving
                    (get bonded-ustx record)
                    u0)), queued-sats: (- (get queued-sats record) joining-sats), queued-ustx: (- (get queued-ustx record) joining-ustx), exit-epoch: (if leaving
                  none
                  (get exit-epoch record)) }) })))))

(define-private (accrue-stash (record { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }))
  (match (get tail-epoch record)
    epoch
    (let ((index (default-to u0 (get reward-index (map-get? epochs epoch)))))
      (merge record { pending: (+ (get pending record) (/ (* (get tail-shares record) (- index (get tail-index record))) PRECISION)), tail-index: index, tail-epoch: (if (is-epoch-settled epoch)
            none
            (some epoch)), tail-shares: (if (is-epoch-settled epoch)
            u0
            (get tail-shares record)) }))
    record))

(define-private (accrue-current (record { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }))
  (let ((index (default-to u0 (get reward-index (map-get? epochs (get settled-epoch record))))))
    (merge record { pending: (+ (get pending record) (/ (* (get shares record) (- index (get reward-index record))) PRECISION)), reward-index: index })))

(define-private (release-if-finished (record { shares: uint, bonded-sats: uint, bonded-ustx: uint, queued-sats: uint, queued-ustx: uint, queued-epoch: uint, released-sats: uint, released-ustx: uint, settled-epoch: uint, reward-index: uint, pending: uint, tail-epoch: (optional uint), tail-shares: uint, tail-index: uint, exit-epoch: (optional uint) }))
  (if (and (var-get finished) (> (+ (get bonded-sats record) (get bonded-ustx record)) u0))
    (merge record { released-sats: (+ (get released-sats record) (get bonded-sats record)), released-ustx: (+ (get released-ustx record) (get bonded-ustx record)), bonded-sats: u0, bonded-ustx: u0 })
    record))


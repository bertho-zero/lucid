;; clarity: 2
;; expect: lucid
;; dep: import-counter
;; migration: written `block.tenure_height`
;; lucid: map admins: Map<principal, bool>; init { // A mint whose response nothing reads. let _ = share.mint(1000, OWNER);
;; lucid: admins[OWNER] = true; // the deployer
;; lucid: started = block.tenure_height > 0;
;; lucid: let _ = register('ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5); let _ = refuse();
;; lucid: let _ = .import-counter.bump(); let _ = .import-counter.fail(); last_call = .import-counter.bump()!;
;; lucid: share.mint(10, OWNER)?;
;; lucid: require(tx.sender == OWNER,
;; lucid: let amount = 5; let to = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5; share.transfer(amount, OWNER, to)?; total += amount;
;; lucid: let amount_2 = 7; print(amount_2); let _ = share.burn(amount_2, OWNER);
;; lucid: print("begun"); total += 1; let _ = share.mint(3, OWNER); }
;; Code run at deployment (step 18d), each kind of form that mainnet runs there, in one `init`
;; at the place of the first: a mint, a map write, a variable, calls of the contract's own
;; functions and of another contract, print, try!, asserts!, let, begin (Clarity 2).
(define-fungible-token share u1000000)
(define-constant owner tx-sender)
(define-data-var started bool false)
(define-data-var total uint u0)
(define-data-var last-call uint u0)
(define-map admins principal bool)

;; A mint whose response nothing reads.
(ft-mint? share u1000 owner)
;; A map written, and a variable.
(map-set admins owner true) ;; the deployer
(var-set started (> block-height u0))

(define-private (register (who principal))
  (begin
    (map-set admins who true)
    (var-set total (+ (var-get total) u1))
    (ok true)))

(define-public (refuse)
  (begin
    (var-set total u99)
    (err u1)))

;; The contract's own functions: a private one, and a public one whose error undoes its write.
(register 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)
(refuse)
;; Another contract: a call that counts, one that fails and is undone, one whose value is read.
(contract-call? .import-counter bump)
(contract-call? .import-counter fail)
(var-set last-call (unwrap-panic (contract-call? .import-counter bump)))
(print {event: "deployed", owner: owner})
(try! (ft-mint? share u10 owner))
(asserts! (is-eq tx-sender owner) (err u2))
;; Two `let`, each binding `amount`.
(let ((amount u5) (to 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))
  (try! (ft-transfer? share amount owner to))
  (var-set total (+ (var-get total) amount)))
(let ((amount u7))
  (print amount)
  (ft-burn? share amount owner))
(begin
  (print "begun")
  (var-set total (+ (var-get total) u1))
  (ft-mint? share u3 owner))

;; A constant declared after that code, which does not read what it writes.
(define-constant limit (* u2 u50))
(define-read-only (get-started) (var-get started))
(define-read-only (get-total) (var-get total))
(define-read-only (get-last-call) (var-get last-call))
(define-read-only (get-limit) limit)
(define-read-only (is-admin) (default-to false (map-get? admins owner)))
(define-read-only (is-other-admin) (default-to false (map-get? admins 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))
(define-read-only (balance) (ft-get-balance share owner))
(define-read-only (supply) (ft-get-supply share))
(define-read-only (counted) (contract-call? .import-counter get-count))

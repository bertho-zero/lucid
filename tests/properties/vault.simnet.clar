;; #[env(simnet)]
(define-constant SMALL u10)

;; #[env(simnet)]
(define-private (least (a uint) (b uint))
  (if (< a b)
    a
    b))

;; #[env(simnet)]
(define-private (test-a-deposit-adds-its-amount (amount uint))
  (let ((small (least amount SMALL)))
    (asserts! (and (> small u0) (<= (+ (var-get total) small) CAPACITY)) (ok false))
    (let ((before (deposit-of tx-sender))
          (total-before (var-get total)))
      (let ((lucid-x-t0 (deposit small)))
        (asserts! (is-ok lucid-x-t0) (err (concat "src/Vault.test.luc:15:9: deposit(small)? gave (err u" (concat (int-to-ascii (unwrap-err-panic lucid-x-t0)) ")"))))
        (unwrap-panic lucid-x-t0))
      (asserts! (is-eq (deposit-of tx-sender) (+ before small)) (err "src/Vault.test.luc:16:9: assert(deposit_of(tx.sender) == before + small)"))
      (asserts! (is-eq (var-get total) (+ total-before small)) (err "src/Vault.test.luc:17:9: assert(total == total_before + small)"))
      (ok true))))

;; #[env(simnet)]
(define-private (test-a-refused-deposit-changes-nothing (amount uint))
  (begin
    (asserts! (> (+ (var-get total) amount) CAPACITY) (ok false))
    (let ((before (var-get total)))
      (asserts! (is-eq (deposit amount) ERR_FULL) (err "src/Vault.test.luc:24:9: assert(deposit(amount) == ERR_FULL)"))
      (asserts! (is-eq (var-get total) before) (err "src/Vault.test.luc:25:9: assert(total == before)"))
      (ok true))))

;; #[env(simnet)]
(define-private (test-signs-and-reads (x int))
  (begin
    (asserts! (and (>= x 0) (> (deposit-of tx-sender) u0)) (ok false))
    (let ((lucid-unused-t2 (let ((lucid-x-t1 (signed x)))
            (asserts! (is-ok lucid-x-t1) (err (concat "src/Vault.test.luc:31:17: signed(x)? gave (err " (concat (int-to-ascii (unwrap-err-panic lucid-x-t1)) ")"))))
            (unwrap-panic lucid-x-t1)))
          (lucid-unused-t3 (unwrap! (map-get? deposits tx-sender) (err "src/Vault.test.luc:32:17: deposits[tx.sender]? gave none"))))
      (ok true))))

;; #[env(simnet)]
(define-read-only (invariant-within-capacity)
  (<= (var-get total) CAPACITY))

;; #[env(simnet)]
(define-read-only (invariant-counted)
  (or (> (default-to u0 (get called (map-get? context "deposit"))) u0) (is-eq (var-get total) u0)))

;; #[env(simnet)]
(define-map context (string-ascii 128) { called: uint })

;; #[env(simnet)]
(define-private (update-context (function-name (string-ascii 128)) (called uint))
  (ok (map-set context function-name { called: called })))


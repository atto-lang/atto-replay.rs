; Bounded refinement of first mismatch selection for lengths 0..4.
; Equality flags abstract full event equality; no trace parser or runtime proof.
(set-logic QF_LIA)
(declare-const a Int)
(declare-const b Int)
(declare-const e0 Bool)
(declare-const e1 Bool)
(declare-const e2 Bool)
(declare-const e3 Bool)
(define-fun n () Int (ite (<= a b) a b))
(define-fun diff ((i Int)) Bool
  (and (< i n) (not (ite (= i 0) e0 (ite (= i 1) e1 (ite (= i 2) e2 e3))))))
(define-fun tail () Int (ite (= a b) (- 1) n))
(define-fun result () Int
  (ite (diff 0) 0 (ite (diff 1) 1 (ite (diff 2) 2 (ite (diff 3) 3 tail)))))
(define-fun same () Bool
  (and (= a b) (not (or (diff 0) (diff 1) (diff 2) (diff 3)))))
(assert (and (<= 0 a) (<= a 4) (<= 0 b) (<= b 4)))
; Equality iff no difference.
(push)
(assert (distinct (= result (- 1)) same))
(check-sat)
(pop)
; Every reported position is an actual common-prefix mismatch or length boundary.
(push)
(assert (>= result 0))
(assert (not (or (and (< result n) (diff result))
                 (and (= result n) (distinct a b)))))
(check-sat)
(pop)
; No earlier common-prefix mismatch can be missed.
(push)
(assert (>= result 0))
(assert (or (and (< 0 result) (diff 0)) (and (< 1 result) (diff 1))
            (and (< 2 result) (diff 2)) (and (< 3 result) (diff 3))))
(check-sat)
(pop)
; Distinct lengths with equal common prefix report that prefix length.
(push)
(assert (distinct a b))
(assert (not (or (diff 0) (diff 1) (diff 2) (diff 3))))
(assert (distinct result n))
(check-sat)
(pop)
; Mutant skipping index zero.
(push)
(assert (distinct result (ite (diff 1) 1 (ite (diff 2) 2 (ite (diff 3) 3 tail)))))
(check-sat)
(pop)
; Mutant treating equal prefixes as equal traces.
(push)
(assert (distinct a b))
(assert (not (or (diff 0) (diff 1) (diff 2) (diff 3))))
(assert (distinct result (- 1)))
(check-sat)
(pop)

import sys, importlib.util
spec = importlib.util.spec_from_file_location("m", sys.argv[1]); m = importlib.util.module_from_spec(spec); sys.argv=[sys.argv[0], sys.argv[2]]; spec.loader.exec_module(m)
D=sys.argv[1]
uk_fw = m.load_freq(f"{D}/fw/uk_50k.txt", m.UK_ALPHA); en_fw = m.load_freq(f"{D}/fw/en_50k.txt", m.EN_ALPHA)
uk_dic = m.load_dic(f"{D}/hs/uk_UA.dic", m.UK_ALPHA); en_dic = m.load_dic(f"{D}/hs/en_US.dic", m.EN_ALPHA)
def run(name, tr_uk, tr_en, te_uk, te_en):
    mu=m.NGram(3,m.UK_ALPHA); mu.train(tr_uk); me=m.NGram(3,m.EN_ALPHA); me.train(tr_en)
    for lang,test in (("uk",te_uk),("en",te_en)):
        tot=err=0; ex=[]
        for w,f in test:
            if not 3<=len(w)<=5: continue
            if lang=="uk": ok = mu.score(w,m.UK_ALPHA) > me.score(m.to_en(w),m.EN_ALPHA)
            else: ok = me.score(w,m.EN_ALPHA) > mu.score(m.to_uk(w),m.UK_ALPHA)
            tot+=1
            if not ok: err+=1; ex.append(w)
        print(f"{name} true={lang} len3-5: {err}/{tot} = {100*err/tot:.1f}%  e.g. {ex[:30]}")
import math
# B: train on frequency tokens (even ranks, log-weighted), test on odd ranks
U=uk_fw[:40000]; E=en_fw[:40000]
lw=lambda L:[(w,1+math.log(f)) for w,f in L]
run("freq-split", lw(U[0::2]), lw(E[0::2]), U[1::2][:10000], E[1::2][:10000])
run("freq+hunspell", lw(U[0::2])+[(w,1) for w in uk_dic], lw(E[0::2])+[(w,1) for w in en_dic], U[1::2][:10000], E[1::2][:10000])

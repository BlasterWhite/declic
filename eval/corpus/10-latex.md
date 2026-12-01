La solution est $$y(x)=\frac{1}{3}\sin(x)+\frac{1}{3}\sin(2x)$$

**1. Équation homogène** $y''+4y=0$

L'équation caractéristique $r^2+4=0$ donne $r=\pm 2i$, donc :
$$y_h(x)=A\cos(2x)+B\sin(2x)$$

**2. Solution particulière**

$\sin(x)$ n'est pas solution de l'équation homogène, il n'y a donc pas de résonance. Comme l'équation ne contient pas de terme en $y'$, on cherche $y_p=C\sin(x)$ :
$$-C\sin(x)+4C\sin(x)=\sin(x)\implies C=\frac{1}{3}$$

**3. Conditions initiales**

La solution générale est $y=A\cos(2x)+B\sin(2x)+\frac{1}{3}\sin(x)$.

- $y(0)=0$ donne $A=0$.
- $y'(0)=2B+\frac{1}{3}=1$ donne $B=\frac{1}{3}$.

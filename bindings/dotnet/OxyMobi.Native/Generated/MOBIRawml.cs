namespace OxyMobi.Native;

public unsafe partial struct MOBIRawml
{
    [NativeTypeName("size_t")]
    public nuint version;

    public MOBIFdst* fdst;

    public MOBIIndx* skel;

    public MOBIIndx* frag;

    public MOBIIndx* guide;

    public MOBIIndx* ncx;

    public MOBIIndx* orth;

    public MOBIIndx* infl;

    public MOBIPart* flow;

    public MOBIPart* markup;

    public MOBIPart* resources;
}
